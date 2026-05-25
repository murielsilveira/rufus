use std::fmt;

use chrono::SecondsFormat;
use nu_ansi_term::{Color, Style};
use tracing::Event;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::FmtContext;
use tracing_subscriber::fmt::format::{self, FormatEvent, FormatFields, Writer};
use tracing_subscriber::registry::LookupSpan;

const DEFAULT_LOG_FILTER: &str = "info,sqlx::query=trace";
const LABEL_WIDTH: usize = 4;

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
        if event.metadata().target() == "sqlx::query" {
            return format_sql_query(writer, event);
        }

        if event.metadata().target() == "rufus::http" {
            return format_http_request(writer, event);
        }

        format_default(ctx, writer, event)
    }
}

fn timestamp() -> String {
    chrono::Utc::now().to_rfc3339_opts(SecondsFormat::Micros, true)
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
            "{}{}{}  ",
            style.prefix(),
            timestamp(),
            style.suffix()
        )
    } else {
        write!(writer, "{}  ", timestamp())
    }
}

fn write_label(writer: &mut Writer<'_>, label: &str, color: Color) -> fmt::Result {
    let padded = format!("{label:width$}", width = LABEL_WIDTH);
    if writer.has_ansi_escapes() {
        write!(writer, "{}", color.paint(padded))
    } else {
        write!(writer, "{padded}")
    }
}

fn write_log_line(
    writer: &mut Writer<'_>,
    label: &str,
    label_color: Color,
    body: &str,
    body_color: Color,
) -> fmt::Result {
    write_timestamp(writer)?;
    write_label(writer, label, label_color)?;
    write!(writer, " ")?;
    if writer.has_ansi_escapes() {
        writeln!(writer, "{}", body_color.paint(body))
    } else {
        writeln!(writer, "{body}")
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
    let label = level.as_str();
    let target = event.metadata().target();
    let color = level_color(level);

    write_timestamp(&mut writer)?;
    write_label(&mut writer, label, color)?;
    write!(writer, " ")?;

    if writer.has_ansi_escapes() {
        let dimmed = Style::new().dimmed();
        write!(writer, "{}{} ", dimmed.paint(target), dimmed.paint(":"))?;
        writeln!(writer, "{}", color.paint(message))
    } else {
        writeln!(writer, "{target}: {message}")
    }
}

fn format_sql_query(mut writer: Writer<'_>, event: &Event<'_>) -> fmt::Result {
    let mut visitor = SqlxQueryVisitor::default();
    event.record(&mut visitor);

    let statement = visitor
        .statement
        .or(visitor.summary)
        .map(|sql| sql.trim().to_string())
        .filter(|sql| !sql.is_empty());

    let Some(statement) = statement else {
        return Ok(());
    };

    let elapsed = visitor.elapsed.unwrap_or_else(|| "?".to_string());
    let body = format!("{elapsed}  {statement}");
    let color = Color::Cyan;

    write_log_line(&mut writer, "SQL", color, &body, color)
}

fn format_http_request(mut writer: Writer<'_>, event: &Event<'_>) -> fmt::Result {
    let mut visitor = MessageVisitor::default();
    event.record(&mut visitor);

    let Some(message) = visitor.message else {
        return Ok(());
    };

    let color = Color::Yellow;
    write_log_line(&mut writer, "HTTP", color, &message, color)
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
struct SqlxQueryVisitor {
    summary: Option<String>,
    statement: Option<String>,
    elapsed: Option<String>,
}

impl tracing::field::Visit for SqlxQueryVisitor {
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        match field.name() {
            "summary" => self.summary = Some(value.to_string()),
            "db.statement" => self.statement = Some(value.to_string()),
            "elapsed" => self.elapsed = Some(value.to_string()),
            _ => {}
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
