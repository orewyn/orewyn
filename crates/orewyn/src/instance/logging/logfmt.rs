//! One log line in logfmt: `time`, `level`, `target` and `msg`, then the
//! attributes ([telemetry](../../../../../docs/design/telemetry.md#logs)).

use std::fmt::{self, Write as _};

use opentelemetry::Context;
use opentelemetry::trace::TraceContextExt as _;
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::{FormatTime as _, SystemTime};
use tracing_subscriber::fmt::{FmtContext, FormatEvent, FormatFields};
use tracing_subscriber::registry::LookupSpan;

use crate::plugin::logs::OwnAttributes;

const RESET: &str = "\u{1b}[0m";
const DIM: &str = "\u{1b}[2m";
const BOLD: &str = "\u{1b}[1m";

/// The event format of every text output.
#[derive(Debug, Clone, Copy)]
pub(super) struct Logfmt;

impl<S, N> FormatEvent<S, N> for Logfmt
where
    S: Subscriber + for<'a> LookupSpan<'a>,
    N: for<'a> FormatFields<'a> + 'static,
{
    fn format_event(
        &self,
        _: &FmtContext<'_, S, N>,
        mut to: Writer<'_>,
        event: &Event<'_>,
    ) -> fmt::Result {
        let ansi = to.has_ansi_escapes();
        let mut fields = Fields {
            message: String::new(),
            attributes: String::new(),
            scratch: String::new(),
            ansi,
        };
        event.record(&mut fields);
        let mut line = String::new();
        key(&mut line, "time", ansi);
        SystemTime.format_time(&mut Writer::new(&mut line))?;
        line.push(' ');
        let level = *event.metadata().level();
        key(&mut line, "level", ansi);
        painted(&mut line, level_name(level), ansi.then(|| colour(level)));
        line.push(' ');
        key(&mut line, "target", ansi);
        value(&mut line, event.metadata().target());
        line.push(' ');
        key(&mut line, "msg", ansi);
        let mut message = String::new();
        value(&mut message, &fields.message);
        painted(&mut line, &message, ansi.then_some(BOLD));
        trace(&mut line, ansi)?;
        writeln!(to, "{line}{}", fields.attributes)
    }
}

/// The trace and the span that the line belongs to, when they are exported.
fn trace(line: &mut String, ansi: bool) -> fmt::Result {
    let cx = Context::current();
    let span = cx.span();
    let span = span.span_context();
    if span.is_valid() && span.is_sampled() {
        for (name, id) in [
            ("trace_id", span.trace_id().to_string()),
            ("span_id", span.span_id().to_string()),
        ] {
            line.push(' ');
            key(line, name, ansi);
            line.write_str(&id)?;
        }
    }
    Ok(())
}

const fn level_name(level: Level) -> &'static str {
    match level {
        Level::ERROR => "error",
        Level::WARN => "warn",
        Level::INFO => "info",
        Level::DEBUG => "debug",
        Level::TRACE => "trace",
    }
}

const fn colour(level: Level) -> &'static str {
    match level {
        Level::ERROR => "\u{1b}[31m",
        Level::WARN => "\u{1b}[33m",
        Level::INFO => "\u{1b}[32m",
        Level::DEBUG => "\u{1b}[34m",
        Level::TRACE => "\u{1b}[35m",
    }
}

fn painted(out: &mut String, text: &str, colour: Option<&str>) {
    if let Some(colour) = colour {
        out.push_str(colour);
        out.push_str(text);
        out.push_str(RESET);
    } else {
        out.push_str(text);
    }
}

fn key(out: &mut String, name: &str, ansi: bool) {
    painted(out, name, ansi.then_some(DIM));
    out.push('=');
}

/// Writes `text` bare, or quoted when a parser could not tell where it ends.
fn value(out: &mut String, text: &str) {
    let bare = |c: char| !c.is_whitespace() && !c.is_control() && !matches!(c, '"' | '=' | '\\');
    if !text.is_empty() && text.chars().all(bare) {
        out.push_str(text);
    } else {
        out.push('"');
        escape(out, text);
        out.push('"');
    }
}

/// Writes `text` as it stands between quotes. No control character is left, so
/// a value can neither start a line of its own nor reach the terminal.
pub(crate) fn escape(out: &mut String, text: &str) {
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {
                let _ = write!(out, "\\u{:04x}", u32::from(c));
            }
            c => out.push(c),
        }
    }
}

/// The message and the attributes of one event.
struct Fields {
    message: String,
    /// Each with a space before it.
    attributes: String,
    scratch: String,
    ansi: bool,
}

impl Fields {
    fn attribute(&mut self, name: &str, text: &str) {
        self.attributes.push(' ');
        key(&mut self.attributes, name, self.ansi);
        value(&mut self.attributes, text);
    }
}

impl Visit for Fields {
    fn record_str(&mut self, field: &Field, text: &str) {
        if field.name() == "message" {
            text.clone_into(&mut self.message);
        } else {
            self.attribute(field.name(), text);
        }
    }

    fn record_error(&mut self, field: &Field, error: &(dyn std::error::Error + 'static)) {
        if let Some(own) = error.downcast_ref::<OwnAttributes>() {
            for (name, value) in &own.0 {
                self.attribute(name, &value.to_string());
            }
        } else {
            self.record_debug(field, &format_args!("{error}"));
        }
    }

    fn record_debug(&mut self, field: &Field, shown: &dyn fmt::Debug) {
        let mut text = std::mem::take(&mut self.scratch);
        text.clear();
        let _ = write!(text, "{shown:?}");
        self.record_str(field, &text);
        self.scratch = text;
    }
}

#[cfg(test)]
#[path = "logfmt_tests.rs"]
mod tests;
