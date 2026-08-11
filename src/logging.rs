use std::fmt::{self, Write as _};
use std::time::Duration;

use chrono::{Datelike, Timelike, Utc};
use nu_ansi_term::{Color, Style};
use tracing::Event;
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::FmtContext;
use tracing_subscriber::fmt::format::{self, FormatEvent, FormatFields, Writer};
use tracing_subscriber::registry::LookupSpan;

const DEFAULT_LOG_FILTER: &str = "info,sqlx::query=trace,rufus=trace";

// {date:27} {level:5} {target}: {message}
// {date:27} {label:4} {time:8} {message}
const LABEL_WIDTH: usize = 4;
const TIME_WIDTH: usize = 8;
const LEVEL_WIDTH: usize = 5;

pub fn init() {
    let env_filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(DEFAULT_LOG_FILTER));

    tracing_subscriber::fmt()
        .event_format(Formatter)
        .with_env_filter(env_filter)
        .init();
}

struct Formatter;

impl<S, N> FormatEvent<S, N> for Formatter
where
    S: tracing::Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        ctx: &FmtContext<'_, S, N>,
        mut writer: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        match event.metadata().target() {
            "sqlx::query" => format_sql(&mut writer, event),
            "rufus::http" => format_http(&mut writer, event),
            _ => format_level(ctx, writer, event),
        }
    }
}

fn format_sql(writer: &mut Writer<'_>, event: &Event<'_>) -> fmt::Result {
    let mut fields = SqlFields::default();
    event.record(&mut fields);

    let Some(sql) = fields
        .statement
        .as_deref()
        .or(fields.summary.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Ok(());
    };

    write_date(writer)?;
    color_line(writer, Color::Cyan, |w| {
        write_timed_body(w, "SQL", fields.duration())?;
        write!(w, "{sql}")
    })
}

fn format_http(writer: &mut Writer<'_>, event: &Event<'_>) -> fmt::Result {
    let mut fields = HttpFields::default();
    event.record(&mut fields);

    let (Some(method), Some(path), Some(status), Some(elapsed_secs)) = (
        fields.method.as_deref(),
        fields.path.as_deref(),
        fields.status,
        fields.elapsed_secs,
    ) else {
        return Ok(());
    };

    write_date(writer)?;
    color_line(writer, Color::Yellow, |w| {
        write_timed_body(w, "HTTP", Duration::from_secs_f64(elapsed_secs))?;
        write!(w, "{method} {path} {status}")
    })
}

fn format_level<S, N>(
    ctx: &FmtContext<'_, S, N>,
    mut writer: Writer<'_>,
    event: &Event<'_>,
) -> fmt::Result
where
    S: tracing::Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    let mut message = None;
    event.record(&mut MessageField(&mut message));

    let Some(message) = message else {
        return format::Format::default().format_event(ctx, writer, event);
    };

    let level = *event.metadata().level();
    let color = level_color(level);
    let target = event.metadata().target();
    let level_str = level.as_str();

    write_date(&mut writer)?;

    if writer.has_ansi_escapes() {
        let dim = Style::new().dimmed();
        write!(writer, " ")?;
        write!(writer, "{}", color.prefix())?;
        write_level_col(&mut writer, level_str)?;
        write!(writer, "{}", color.suffix())?;
        write!(writer, " {}{} ", dim.paint(target), dim.paint(":"))?;
        write!(writer, "{}", color.prefix())?;
        writeln!(writer, "{message}{}", color.suffix())
    } else {
        write_level_body(&mut writer, level_str)?;
        writeln!(writer, " {target}: {message}")
    }
}

fn write_level_body(writer: &mut impl fmt::Write, level: &str) -> fmt::Result {
    write!(writer, " ")?;
    write_level_col(writer, level)
}

fn write_level_col(writer: &mut impl fmt::Write, level: &str) -> fmt::Result {
    write!(writer, "{level:<LEVEL_WIDTH$}")
}

fn write_date(writer: &mut Writer<'_>) -> fmt::Result {
    let now = Utc::now();
    let dim = Style::new().dimmed();

    if writer.has_ansi_escapes() {
        write!(writer, "{}", dim.prefix())?;
    }
    write!(
        writer,
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:06}Z",
        now.year(),
        now.month(),
        now.day(),
        now.hour(),
        now.minute(),
        now.second(),
        now.timestamp_subsec_micros()
    )?;
    if writer.has_ansi_escapes() {
        write!(writer, "{}", dim.suffix())?;
    }
    Ok(())
}

fn color_line(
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

fn write_timed_body(writer: &mut impl fmt::Write, label: &str, duration: Duration) -> fmt::Result {
    write!(writer, " ")?;
    write!(writer, "{label:<LABEL_WIDTH$}")?;
    write!(writer, " ")?;
    write_time(writer, duration.as_secs_f64() * 1000.0)?;
    write!(writer, " ")
}

fn write_time(writer: &mut impl fmt::Write, ms: f64) -> fmt::Result {
    let text = format!("{ms:.2}ms");
    if text.len() < TIME_WIDTH {
        for _ in 0..TIME_WIDTH - text.len() {
            write!(writer, " ")?;
        }
    }
    write!(writer, "{text}")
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

#[derive(Default)]
struct SqlFields {
    summary: Option<String>,
    statement: Option<String>,
    elapsed_secs: Option<f64>,
}

impl SqlFields {
    fn duration(&self) -> Duration {
        self.elapsed_secs
            .map(Duration::from_secs_f64)
            .unwrap_or_default()
    }
}

impl tracing::field::Visit for SqlFields {
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        match field.name() {
            "summary" | "message" if self.summary.is_none() => {
                self.summary = Some(value.to_owned());
            }
            "db.statement" if !value.is_empty() => self.statement = Some(value.to_owned()),
            _ => {}
        }
    }

    fn record_f64(&mut self, field: &tracing::field::Field, value: f64) {
        if field.name() == "elapsed_secs" {
            self.elapsed_secs = Some(value);
        }
    }

    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn fmt::Debug) {
        if matches!(field.name(), "summary" | "message") && self.summary.is_none() {
            self.summary = Some(debug_to_string(value));
        }
    }
}

#[derive(Default)]
struct HttpFields {
    method: Option<String>,
    path: Option<String>,
    status: Option<u16>,
    elapsed_secs: Option<f64>,
}

impl tracing::field::Visit for HttpFields {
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

    fn record_debug(&mut self, _: &tracing::field::Field, _: &dyn fmt::Debug) {}
}

struct MessageField<'a>(&'a mut Option<String>);

impl tracing::field::Visit for MessageField<'_> {
    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        if field.name() == "message" {
            *self.0 = Some(value.to_owned());
        }
    }

    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn fmt::Debug) {
        if field.name() == "message" && self.0.is_none() {
            *self.0 = Some(debug_to_string(value));
        }
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn info_log_line() {
        let mut line = String::new();
        write_level_body(&mut line, "INFO").unwrap();
        write!(line, " rufus: listening on 0.0.0.0:9001").unwrap();
        assert_eq!(line, " INFO  rufus: listening on 0.0.0.0:9001");
    }

    #[test]
    fn trace_log_line() {
        let mut line = String::new();
        write_level_body(&mut line, "TRACE").unwrap();
        write!(line, " rufus::boards: sample trace").unwrap();
        assert_eq!(line, " TRACE rufus::boards: sample trace");
    }

    #[test]
    fn sql_log_line() {
        let mut line = String::new();
        write_timed_body(&mut line, "SQL", Duration::from_secs_f64(0.003_79)).unwrap();
        write!(line, "SELECT id FROM boards").unwrap();
        assert_eq!(line, " SQL    3.79ms SELECT id FROM boards");
    }

    #[test]
    fn http_log_line() {
        let mut short = String::new();
        write_timed_body(&mut short, "HTTP", Duration::from_secs_f64(0.005_25)).unwrap();
        write!(short, "GET /api/v1/boards 200").unwrap();
        assert_eq!(short, " HTTP   5.25ms GET /api/v1/boards 200");

        let mut long = String::new();
        write_timed_body(&mut long, "HTTP", Duration::from_secs_f64(1.006_45)).unwrap();
        write!(long, "GET /api/v1/boards/1 200").unwrap();
        assert_eq!(long, " HTTP 1006.45ms GET /api/v1/boards/1 200");
    }
}
