//! One line as it was logged, and as a follower gets it.

use std::fmt;

use serde_json::{Map, Value, json};
use tracing::field::{Field, Visit};
use tracing::{Event, Level};
use tracing_subscriber::fmt::format::Writer;
use tracing_subscriber::fmt::time::{FormatTime as _, SystemTime};

use crate::instance::redact;
use crate::plugin::logs::{OwnAttributes, cut};

/// One line as it was logged, not cleaned yet.
pub(super) struct Line {
    time: String,
    pub(super) level: Level,
    target: String,
    message: String,
    attributes: Vec<(String, Value)>,
}

impl Line {
    pub(super) fn of(event: &Event<'_>) -> Self {
        let mut time = String::new();
        // Writing to a string does not fail.
        let _ = SystemTime.format_time(&mut Writer::new(&mut time));
        let mut line = Self {
            time,
            level: *event.metadata().level(),
            target: event.metadata().target().to_owned(),
            message: String::new(),
            attributes: Vec::new(),
        };
        event.record(&mut line);
        line
    }

    pub(super) fn plugin(&self) -> Option<&str> {
        let found = self.attributes.iter().find(|(name, _)| name == "plugin.id");
        found.and_then(|(_, id)| id.as_str())
    }

    fn add(&mut self, field: &Field, value: Value) {
        match (field.name(), value) {
            ("message", Value::String(text)) => self.message = text,
            // A line of the `log` crate names its target in a field.
            ("log.target", Value::String(text)) => self.target = text,
            (name, _) if name.starts_with("log.") => {}
            (name, value) => self.attributes.push((name.to_owned(), value)),
        }
    }

    /// The line as a client gets it, redacted as the log files are.
    pub(super) fn clean(&self, addresses: bool) -> Value {
        let text = |raw: &str| cut(redact::line(raw, addresses));
        let attributes: Map<String, Value> = self
            .attributes
            .iter()
            .map(|(name, value)| {
                let raw = value
                    .as_str()
                    .map_or_else(|| value.to_string(), str::to_owned);
                let clean = text(&raw);
                // A number or a flag stays one unless it had to be changed.
                let value = if clean == raw {
                    value.clone()
                } else {
                    Value::String(clean)
                };
                (text(name), value)
            })
            .collect();
        json!({
            "time": self.time,
            "level": self.level.as_str().to_ascii_lowercase(),
            "target": self.target,
            "message": text(&self.message),
            "attributes": attributes,
        })
    }
}

impl Visit for Line {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.add(field, value.into());
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.add(field, value.into());
    }

    fn record_i64(&mut self, field: &Field, value: i64) {
        self.add(field, value.into());
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        self.add(field, value.into());
    }

    fn record_f64(&mut self, field: &Field, value: f64) {
        self.add(field, value.into());
    }

    fn record_error(&mut self, field: &Field, error: &(dyn std::error::Error + 'static)) {
        if let Some(own) = error.downcast_ref::<OwnAttributes>() {
            for (name, value) in &own.0 {
                self.attributes
                    .push((name.clone(), value.to_string().into()));
            }
        } else {
            self.add(field, error.to_string().into());
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.add(field, format!("{value:?}").into());
    }
}
