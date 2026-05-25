use std::fmt;
use std::time::Duration;

use chrono::SecondsFormat;
use nu_ansi_term::{Color, Style};
use tracing::Event;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::FmtContext;
use tracing_subscriber::fmt::format::{self, FormatEvent, FormatFields, Writer};
use tracing_subscriber::registry::LookupSpan;

const DEFAULT_LOG_FILTER: &str = "info,sqlx::query=trace";
const LABEL_WIDTH: usize = 4;
const TIMED_LABEL_WIDTH: usize = 7;
const DURATION_WIDTH: usize = 8; // "999.22ms"

pub fn init() {
    let env_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_LOG_FILTER));

    tracing_subscriber::fmt()
        .event_format(EventFormat)
        .with_env_filter(env_filter)
        .init();
}

struct EventFormat;

impl<S, N> FormatEvent<S, N> for EventFormat
where
    S: tracing::Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        match event.metadata().target() {
            "sqlx::query" => format_sql_query(writer, event),
            "rufus::http" => format_http_request(writer, event),
            _ => format_default(ctx, writer, event),
        }
    }
}

fn timestamp() -> String {
    chrono::Utc::now().to_rfc3339_opts(SecondsFormat::Micros, true)
}

fn format_ms(duration: Duration) -> String {
    format!("{:.2}ms", duration.as_secs_f64() * 1000.0)
}

fn format_timed_line(label: &str, duration: Duration, rest: &str) -> String {
    let ms = format_ms(duration);

    if ms.len() > DURATION_WIDTH {
        format!("{label}  {ms} {rest}")
    } else if ms.len() == DURATION_WIDTH {
        format!("{label} {ms} {rest}")
    } else {
        format!("{label:<width$}{ms:<7}{rest}", width = TIMED_LABEL_WIDTH)
    }
}

fn level_color(level: tracing::Level) -> Color {
    match level {
        tracing::Level::TRACE => Color::Purple,
        tracing::Level::DEBUG => Color::Blue,
        tracing::Level::INFO => Color::Green,
        tracing::Level::WARN => Color::Yellow,
        tracing::Level::ERROR => Color::Red,
    }
}

fn write_timestamp(writer: &mut Writer<'_>) -> fmt::Result {
    if writer.has_ansi_escapes() {
        let style = Style::new().dimmed();
        write!(
            writer,
            "{}{}{} ",
            style.prefix(),
            timestamp(),
            style.suffix()
        )
    } else {
        write!(writer, "{} ", timestamp())
    }
}

fn write_colored_line(writer: &mut Writer<'_>, line: &str, color: Color) -> fmt::Result {
    if writer.has_ansi_escapes() {
        writeln!(writer, "{}", color.paint(line))
    } else {
        writeln!(writer, "{line}")
    }
}

fn format_default<S, N>(
    ctx: &FmtContext<'_, S, N>,
    mut writer: Writer<'_>,
    event: &Event<'_>,
) -> fmt::Result
where
    S: tracing::Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    let mut visitor = MessageVisitor::default();
    event.record(&mut visitor);

    let Some(message) = visitor.message else {
        return format::Format::default().format_event(ctx, writer, event);
    };

    let level = *event.metadata().level();
    let target = event.metadata().target();
    let color = level_color(level);

    write_timestamp(&mut writer)?;

    let label = format!("{:<width$}", level.as_str(), width = LABEL_WIDTH);
    if writer.has_ansi_escapes() {
        write!(writer, "{}", color.paint(label))?;
        let dimmed = Style::new().dimmed();
        write!(writer, " {}{} ", dimmed.paint(target), dimmed.paint(":"))?;
        writeln!(writer, "{}", color.paint(message))
    } else {
        writeln!(writer, "{label} {target}: {message}")
    }
}

fn format_sql_query(mut writer: Writer<'_>, event: &Event<'_>) -> fmt::Result {
    let mut visitor = SqlxQueryVisitor::default();
    event.record(&mut visitor);

    let duration = sql_duration(&visitor);
    let statement = visitor
        .statement
        .or(visitor.summary)
        .map(|sql| sql.trim().to_string())
        .filter(|sql| !sql.is_empty());

    let Some(statement) = statement else {
        return Ok(());
    };

    write_timestamp(&mut writer)?;
    write_colored_line(
        &mut writer,
        &format_timed_line("SQL", duration, &statement),
        Color::Cyan,
    )
}

fn format_http_request(mut writer: Writer<'_>, event: &Event<'_>) -> fmt::Result {
    let mut visitor = HttpRequestVisitor::default();
    event.record(&mut visitor);

    let (Some(method), Some(path), Some(status), Some(elapsed_secs)) = (
        visitor.method,
        visitor.path,
        visitor.status,
        visitor.elapsed_secs,
    ) else {
        return Ok(());
    };

    let rest = format!("{method} {path} {status}");
    write_timestamp(&mut writer)?;
    write_colored_line(
        &mut writer,
        &format_timed_line("HTTP", Duration::from_secs_f64(elapsed_secs), &rest),
        Color::Yellow,
    )
}

fn sql_duration(visitor: &SqlxQueryVisitor) -> Duration {
    if let Some(secs) = visitor.elapsed_secs {
        return Duration::from_secs_f64(secs);
    }

    visitor
        .elapsed
        .as_deref()
        .map(parse_duration)
        .unwrap_or_default()
}

fn parse_duration(raw: &str) -> Duration {
    if let Some(stripped) = raw.strip_suffix("ms") {
        if let Ok(ms) = stripped.trim().parse::<f64>() {
            return Duration::from_secs_f64(ms / 1000.0);
        }
    }

    if let Some(stripped) = raw.strip_suffix("µs").or_else(|| raw.strip_suffix("us")) {
        if let Ok(us) = stripped.trim().parse::<f64>() {
            return Duration::from_secs_f64(us / 1_000_000.0);
        }
    }

    if let Ok(secs) = raw.trim().parse::<f64>() {
        return Duration::from_secs_f64(secs);
    }

    Duration::default()
}

#[derive(Default)]
struct MessageVisitor {
    message: Option<String>,
}

impl tracing::field::Visit for MessageVisitor {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.message = Some(format!("{value:?}").trim_matches('"').to_string());
        }
    }
}

#[derive(Default)]
struct HttpRequestVisitor {
    method: Option<String>,
    path: Option<String>,
    status: Option<u16>,
    elapsed_secs: Option<f64>,
}

impl tracing::field::Visit for HttpRequestVisitor {
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        match field.name() {
            "method" => self.method = Some(value.to_string()),
            "path" => self.path = Some(value.to_string()),
            _ => {}
        }
    }

    fn record_u64(&mut self, field: &tracing::field::Field, value: u64) {
        if field.name() == "status" {
            self.status = Some(value as u16);
        }
    }

    fn record_f64(&mut self, field: &tracing::field::Field, value: f64) {
        if field.name() == "elapsed_secs" {
            self.elapsed_secs = Some(value);
        }
    }

    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        match field.name() {
            "method" if self.method.is_none() => {
                self.method = Some(format!("{value:?}").trim_matches('"').to_string());
            }
            "path" if self.path.is_none() => {
                self.path = Some(format!("{value:?}").trim_matches('"').to_string());
            }
            "status" if self.status.is_none() => {
                if let Ok(status) = format!("{value:?}").trim_matches('"').parse() {
                    self.status = Some(status);
                }
            }
            "elapsed_secs" if self.elapsed_secs.is_none() => {
                if let Ok(secs) = format!("{value:?}").trim_matches('"').parse() {
                    self.elapsed_secs = Some(secs);
                }
            }
            _ => {}
        }
    }
}

#[derive(Default)]
struct SqlxQueryVisitor {
    summary: Option<String>,
    statement: Option<String>,
    elapsed: Option<String>,
    elapsed_secs: Option<f64>,
}

impl tracing::field::Visit for SqlxQueryVisitor {
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        match field.name() {
            "summary" => self.summary = Some(value.to_string()),
            "db.statement" => self.statement = Some(value.to_string()),
            _ => {}
        }
    }

    fn record_f64(&mut self, field: &tracing::field::Field, value: f64) {
        if field.name() == "elapsed_secs" {
            self.elapsed_secs = Some(value);
        }
    }

    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        match field.name() {
            "summary" if self.summary.is_none() => {
                self.summary = Some(format!("{value:?}").trim_matches('"').to_string());
            }
            "db.statement" if self.statement.is_none() => {
                self.statement = Some(format!("{value:?}").trim_matches('"').to_string());
            }
            "elapsed" if self.elapsed.is_none() => {
                self.elapsed = Some(format!("{value:?}").trim_matches('"').to_string());
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timed_line_matches_examples() {
        assert_eq!(
            format_timed_line("SQL", Duration::from_secs_f64(0.00317), "SELECT 1"),
            "SQL    3.17ms SELECT 1"
        );
        assert_eq!(
            format_timed_line("HTTP", Duration::from_secs_f64(0.00509), "GET / 200"),
            "HTTP   5.09ms GET / 200"
        );
        assert_eq!(
            format_timed_line("HTTP", Duration::from_secs_f64(0.99922), "GET / 200"),
            "HTTP 999.22ms GET / 200"
        );
        assert_eq!(
            format_timed_line("SQL", Duration::from_secs_f64(1.00022), "SELECT 1"),
            "SQL  1000.22ms SELECT 1"
        );
    }
}
