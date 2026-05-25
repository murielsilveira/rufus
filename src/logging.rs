use std::fmt::{self, Write as _};
use std::time::Duration;

use chrono::{Datelike, Timelike, Utc};
use nu_ansi_term::{Color, Style};
use tracing::Event;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::FmtContext;
use tracing_subscriber::fmt::format::{self, FormatEvent, FormatFields, Writer};
use tracing_subscriber::registry::LookupSpan;

const DEFAULT_LOG_FILTER: &str = "info,sqlx::query=trace";
const LABEL_WIDTH: usize = 5; // TRACE, DEBUG, ERROR
const TIMED_LABEL_WIDTH: usize = 7;
const MS_FIELD_WIDTH: usize = 7;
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

fn format_sql_query(mut writer: Writer<'_>, event: &Event<'_>) -> fmt::Result {
    let mut visitor = SqlxQueryVisitor::default();
    event.record(&mut visitor);

    let duration = sql_duration(&visitor);
    let statement = visitor
        .statement
        .as_deref()
        .or(visitor.summary.as_deref())
        .map(str::trim)
        .filter(|sql| !sql.is_empty());

    let Some(statement) = statement else {
        return Ok(());
    };

    write_timestamp(&mut writer)?;
    write_colored_body(&mut writer, Color::Cyan, |writer| {
        write_timed_line(writer, "SQL", duration, statement)
    })
}

fn format_http_request(mut writer: Writer<'_>, event: &Event<'_>) -> fmt::Result {
    let mut visitor = HttpRequestVisitor::default();
    event.record(&mut visitor);

    let (Some(method), Some(path), Some(status), Some(elapsed_secs)) = (
        visitor.method.as_deref(),
        visitor.path.as_deref(),
        visitor.status,
        visitor.elapsed_secs,
    ) else {
        return Ok(());
    };

    write_timestamp(&mut writer)?;
    write_colored_body(&mut writer, Color::Yellow, |writer| {
        write_timed_prefix(writer, "HTTP", Duration::from_secs_f64(elapsed_secs))?;
        write!(writer, "{method} {path} {status}")
    })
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

    let Some(message) = visitor.message.as_deref() else {
        return format::Format::default().format_event(ctx, writer, event);
    };

    let level = *event.metadata().level();
    let target = event.metadata().target();
    let color = level_color(level);
    let level_str = level.as_str();

    write_timestamp(&mut writer)?;

    if writer.has_ansi_escapes() {
        write!(writer, "{}", color.paint(level_str))?;
        for _ in level_str.len()..LABEL_WIDTH {
            write!(writer, " ")?;
        }
        let dimmed = Style::new().dimmed();
        write!(writer, " {}{} ", dimmed.paint(target), dimmed.paint(":"))?;
        writeln!(writer, "{}", color.paint(message))
    } else {
        write_padded_label(&mut writer, level_str, LABEL_WIDTH)?;
        writeln!(writer, " {target}: {message}")
    }
}

fn write_timestamp(writer: &mut Writer<'_>) -> fmt::Result {
    let now = Utc::now();
    let dimmed = Style::new().dimmed();

    if writer.has_ansi_escapes() {
        write!(writer, "{}", dimmed.prefix())?;
    }

    write!(
        writer,
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:06}Z ",
        now.year(),
        now.month(),
        now.day(),
        now.hour(),
        now.minute(),
        now.second(),
        now.timestamp_subsec_micros()
    )?;

    if writer.has_ansi_escapes() {
        write!(writer, "{}", dimmed.suffix())?;
    }

    Ok(())
}

fn write_colored_body(
    writer: &mut Writer<'_>,
    color: Color,
    body: impl FnOnce(&mut Writer<'_>) -> fmt::Result,
) -> fmt::Result {
    if writer.has_ansi_escapes() {
        write!(writer, "{}", color.prefix())?;
        body(writer)?;
        writeln!(writer, "{}", color.suffix())
    } else {
        body(writer)?;
        writeln!(writer)
    }
}

fn write_timed_line(
    writer: &mut impl fmt::Write,
    label: &str,
    duration: Duration,
    rest: &str,
) -> fmt::Result {
    write_timed_prefix(writer, label, duration)?;
    write!(writer, "{rest}")
}

fn write_timed_prefix(
    writer: &mut impl fmt::Write,
    label: &str,
    duration: Duration,
) -> fmt::Result {
    let ms = duration.as_secs_f64() * 1000.0;
    let ms_len = ms_display_len(ms);

    if ms_len > DURATION_WIDTH {
        write!(writer, "{label}  ")?;
        write_ms(writer, ms)?;
        write!(writer, " ")
    } else if ms_len == DURATION_WIDTH {
        write!(writer, "{label} ")?;
        write_ms(writer, ms)?;
        write!(writer, " ")
    } else {
        write_padded_label(writer, label, TIMED_LABEL_WIDTH)?;
        write_ms(writer, ms)?;
        for _ in ms_len..MS_FIELD_WIDTH {
            write!(writer, " ")?;
        }
        Ok(())
    }
}

fn write_padded_label(writer: &mut impl fmt::Write, label: &str, width: usize) -> fmt::Result {
    write!(writer, "{label}")?;
    for _ in label.len()..width {
        write!(writer, " ")?;
    }
    Ok(())
}

fn write_ms(writer: &mut impl fmt::Write, ms: f64) -> fmt::Result {
    write!(writer, "{ms:.2}ms")
}

/// Character length of `{ms:.2}ms` without allocating.
fn ms_display_len(ms: f64) -> usize {
    let cents = (ms * 100.0).round() as i64;
    let int_part = (cents / 100).unsigned_abs();
    let int_digits = if int_part == 0 {
        1
    } else {
        (int_part as f64).log10().floor() as usize + 1
    };
    int_digits + 5 // '.' + 2 decimals + "ms"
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
    if let Some(stripped) = raw.strip_suffix("ms")
        && let Ok(ms) = stripped.trim().parse::<f64>()
    {
        return Duration::from_secs_f64(ms / 1000.0);
    }

    if let Some(stripped) = raw.strip_suffix("µs").or_else(|| raw.strip_suffix("us"))
        && let Ok(us) = stripped.trim().parse::<f64>()
    {
        return Duration::from_secs_f64(us / 1_000_000.0);
    }

    if let Ok(secs) = raw.trim().parse::<f64>() {
        return Duration::from_secs_f64(secs);
    }

    Duration::default()
}

fn debug_to_string(value: &dyn fmt::Debug) -> String {
    let mut buf = String::new();
    let _ = write!(buf, "{value:?}");
    if let Some(unquoted) = buf.strip_prefix('"').and_then(|s| s.strip_suffix('"')) {
        unquoted.to_owned()
    } else {
        buf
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
            "summary" => self.summary = Some(value.to_owned()),
            "db.statement" => self.statement = Some(value.to_owned()),
            _ => {}
        }
    }

    fn record_f64(&mut self, field: &tracing::field::Field, value: f64) {
        if field.name() == "elapsed_secs" {
            self.elapsed_secs = Some(value);
        }
    }

    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn fmt::Debug) {
        if field.name() == "elapsed" && self.elapsed.is_none() {
            self.elapsed = Some(debug_to_string(value));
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
            "method" => self.method = Some(value.to_owned()),
            "path" => self.path = Some(value.to_owned()),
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

    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn fmt::Debug) {
        match field.name() {
            "method" if self.method.is_none() => self.method = Some(debug_to_string(value)),
            "path" if self.path.is_none() => self.path = Some(debug_to_string(value)),
            "status" if self.status.is_none() => {
                if let Ok(status) = debug_to_string(value).parse() {
                    self.status = Some(status);
                }
            }
            "elapsed_secs" if self.elapsed_secs.is_none() => {
                if let Ok(secs) = debug_to_string(value).parse() {
                    self.elapsed_secs = Some(secs);
                }
            }
            _ => {}
        }
    }
}

#[derive(Default)]
struct MessageVisitor {
    message: Option<String>,
}

impl tracing::field::Visit for MessageVisitor {
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        if field.name() == "message" {
            self.message = Some(value.to_owned());
        }
    }

    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn fmt::Debug) {
        if field.name() == "message" && self.message.is_none() {
            self.message = Some(debug_to_string(value));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn format_timed_line(label: &str, duration: Duration, rest: &str) -> String {
        let mut line = String::with_capacity(rest.len() + 32);
        write_timed_line(&mut line, label, duration, rest).expect("format to string");
        line
    }

    fn format_http_line(method: &str, path: &str, status: u16, elapsed_secs: f64) -> String {
        let mut line = String::with_capacity(path.len() + 32);
        write_timed_prefix(&mut line, "HTTP", Duration::from_secs_f64(elapsed_secs))
            .expect("prefix");
        write!(&mut line, "{method} {path} {status}").expect("rest");
        line
    }

    fn format_level_line(level: tracing::Level, target: &str, message: &str) -> String {
        let mut line = String::with_capacity(message.len() + target.len() + 16);
        write_padded_label(&mut line, level.as_str(), LABEL_WIDTH).expect("label");
        write!(&mut line, " {target}: {message}").expect("rest");
        line
    }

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

    #[test]
    fn ms_display_len_matches_formatted_width() {
        for ms in [0.00317, 0.00509, 0.99922, 1.00022, 10.0, 100.0] {
            let mut formatted = String::new();
            write_ms(&mut formatted, ms * 1000.0).unwrap();
            assert_eq!(ms_display_len(ms * 1000.0), formatted.len(), "ms={ms}");
        }
    }

    #[test]
    fn http_line_matches_examples() {
        assert_eq!(
            format_http_line("GET", "/api/v1/boards", 200, 0.00509),
            "HTTP   5.09ms GET /api/v1/boards 200"
        );
    }

    #[test]
    fn debug_to_string_unquotes() {
        assert_eq!(debug_to_string(&"GET"), "GET");
        assert_eq!(debug_to_string(&"/api/v1/boards"), "/api/v1/boards");
    }

    #[test]
    fn level_line_matches_examples() {
        use tracing::Level;

        assert_eq!(
            format_level_line(Level::TRACE, "rufus", "trace"),
            "TRACE rufus: trace"
        );
        assert_eq!(
            format_level_line(Level::DEBUG, "rufus", "debug"),
            "DEBUG rufus: debug"
        );
        assert_eq!(
            format_level_line(Level::INFO, "rufus", "listening"),
            "INFO  rufus: listening"
        );
        assert_eq!(
            format_level_line(Level::WARN, "rufus", "warn"),
            "WARN  rufus: warn"
        );
        assert_eq!(
            format_level_line(Level::ERROR, "rufus", "error"),
            "ERROR rufus: error"
        );
    }

    #[test]
    fn level_labels_are_aligned() {
        use tracing::Level;

        for level in [
            Level::TRACE,
            Level::DEBUG,
            Level::INFO,
            Level::WARN,
            Level::ERROR,
        ] {
            let line = format_level_line(level, "rufus", "msg");
            let label = line.strip_suffix(" rufus: msg").expect("formatted line");
            assert_eq!(label.len(), LABEL_WIDTH, "{level}");
        }
    }
}
