//! One log line in logfmt: `time`, `level`, `target` and `msg`, then the
//! attributes ([telemetry](../../../../../docs/design/telemetry.md#logs)).

use std::borrow::Cow;
use std::fmt::{self, Write as _};

use opentelemetry::Context;
use opentelemetry::trace::{SpanId, TraceContextExt as _, TraceId};
use tracing::field::{Field, Visit};
use tracing::{Event, Level};
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::{FormatTime as _, SystemTime};

use crate::plugin::logs::OwnAttributes;

const RESET: &str = "\u{1b}[0m";
const DIM: &str = "\u{1b}[2m";
const BOLD: &str = "\u{1b}[1m";

/// One event as its thread saw it. The log thread writes it as a line, so what
/// can only be asked on the thread that logs it is held here.
#[derive(Debug)]
pub(super) struct Record {
    time: String,
    pub(super) level: Level,
    target: &'static str,
    message: String,
    attributes: Vec<(Cow<'static, str>, String)>,
    /// The trace and the span that the line belongs to, when they are exported.
    trace: Option<(TraceId, SpanId)>,
}

impl Record {
    pub(super) fn of(event: &Event<'_>) -> Self {
        let mut record = Self::new(*event.metadata().level(), event.metadata().target());
        let cx = Context::current();
        let span = cx.span();
        let span = span.span_context();
        if span.is_valid() && span.is_sampled() {
            record.trace = Some((span.trace_id(), span.span_id()));
        }
        event.record(&mut record);
        record
    }

    /// A line of the log itself, with one attribute.
    pub(super) fn own(level: Level, message: &str, name: &'static str, value: u64) -> Self {
        let mut record = Self::new(level, "orewyn::instance::logging");
        message.clone_into(&mut record.message);
        record.attribute(name.into(), value.to_string());
        record
    }

    fn new(level: Level, target: &'static str) -> Self {
        let mut time = String::new();
        // A clock that cannot be written leaves the time empty, not the line out.
        let _ = SystemTime.format_time(&mut Writer::new(&mut time));
        Self {
            time,
            level,
            target,
            message: String::new(),
            attributes: Vec::new(),
            trace: None,
        }
    }

    fn attribute(&mut self, name: Cow<'static, str>, value: String) {
        self.attributes.push((name, value));
    }

    /// The bytes that the record holds while it waits, about.
    pub(super) fn size(&self) -> usize {
        let attributes: usize = self
            .attributes
            .iter()
            .map(|(name, value)| name.len() + value.len() + size_of_val(name) + size_of_val(value))
            .sum();
        size_of::<Self>() + self.time.len() + self.message.len() + attributes
    }

    /// The line, with its newline. `ansi` paints it for a terminal.
    pub(super) fn line(&self, ansi: bool) -> String {
        let mut line = String::new();
        key(&mut line, "time", ansi);
        line.push_str(&self.time);
        line.push(' ');
        key(&mut line, "level", ansi);
        let colour = ansi.then(|| colour(self.level));
        painted(&mut line, level_name(self.level), colour);
        line.push(' ');
        key(&mut line, "target", ansi);
        value(&mut line, self.target);
        line.push(' ');
        key(&mut line, "msg", ansi);
        let mut message = String::new();
        value(&mut message, &self.message);
        painted(&mut line, &message, ansi.then_some(BOLD));
        if let Some((trace, span)) = self.trace {
            for (name, id) in [
                ("trace_id", trace.to_string()),
                ("span_id", span.to_string()),
            ] {
                line.push(' ');
                key(&mut line, name, ansi);
                line.push_str(&id);
            }
        }
        for (name, text) in &self.attributes {
            line.push(' ');
            key(&mut line, name, ansi);
            value(&mut line, text);
        }
        line.push('\n');
        line
    }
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

impl Visit for Record {
    fn record_str(&mut self, field: &Field, text: &str) {
        if field.name() == "message" {
            text.clone_into(&mut self.message);
        } else {
            self.attribute(field.name().into(), text.to_owned());
        }
    }

    fn record_error(&mut self, field: &Field, error: &(dyn std::error::Error + 'static)) {
        if let Some(own) = error.downcast_ref::<OwnAttributes>() {
            for (name, value) in &own.0 {
                self.attribute(name.clone().into(), value.to_string());
            }
        } else {
            self.record_debug(field, &format_args!("{error}"));
        }
    }

    fn record_debug(&mut self, field: &Field, shown: &dyn fmt::Debug) {
        self.record_str(field, &format!("{shown:?}"));
    }
}

#[cfg(test)]
#[path = "logfmt_tests.rs"]
mod tests;
