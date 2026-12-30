//! The log over OTLP: one log record for each line of the console, with the
//! types of its attributes kept.

use crate::clock::{Clock as _, SystemClock};
use std::fmt;

use opentelemetry::logs::{AnyValue, LogRecord as _, Logger as _, Severity};
use opentelemetry_sdk::logs::{SdkLogRecord, SdkLogger};
use tracing::field::{Field, Visit};
use tracing::{Event, Level, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;

use orewyn_shared::world::telemetry::Value;

use crate::instance::redact;
use crate::plugin::logs::OwnAttributes;

/// Hands each log line to the exporter. The SDK adds the trace that runs.
pub(crate) struct Records {
    pub(super) logger: SdkLogger,
    /// Whether player addresses stay (`log.player-addresses`).
    pub(super) addresses: bool,
}

impl<S: Subscriber> Layer<S> for Records {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        let meta = event.metadata();
        let mut record = self.logger.create_log_record();
        record.set_timestamp(SystemClock.wall());
        record.set_severity_number(severity(*meta.level()));
        record.set_severity_text(meta.level().as_str());
        record.set_target(meta.target());
        event.record(&mut Fields {
            record: &mut record,
            addresses: self.addresses,
        });
        self.logger.emit(record);
    }
}

const fn severity(level: Level) -> Severity {
    match level {
        Level::ERROR => Severity::Error,
        Level::WARN => Severity::Warn,
        Level::INFO => Severity::Info,
        Level::DEBUG => Severity::Debug,
        Level::TRACE => Severity::Trace,
    }
}

/// Writes the fields of a line into its record.
struct Fields<'a> {
    record: &'a mut SdkLogRecord,
    addresses: bool,
}

impl Fields<'_> {
    fn add(&mut self, field: &Field, value: AnyValue) {
        if field.name() == "message" {
            self.record.set_body(value);
        } else {
            self.record.add_attribute(field.name(), value);
        }
    }
}

impl Visit for Fields<'_> {
    fn record_i64(&mut self, field: &Field, value: i64) {
        self.add(field, value.into());
    }

    fn record_u64(&mut self, field: &Field, value: u64) {
        match i64::try_from(value) {
            Ok(value) => self.record_i64(field, value),
            Err(_) => self.record_debug(field, &value),
        }
    }

    fn record_f64(&mut self, field: &Field, value: f64) {
        self.add(field, value.into());
    }

    fn record_bool(&mut self, field: &Field, value: bool) {
        self.add(field, value.into());
    }

    fn record_str(&mut self, field: &Field, value: &str) {
        self.add(field, redact::line(value, self.addresses).into());
    }

    fn record_error(&mut self, field: &Field, error: &(dyn std::error::Error + 'static)) {
        let Some(own) = error.downcast_ref::<OwnAttributes>() else {
            return self.record_debug(field, &format_args!("{error}"));
        };
        for (name, value) in &own.0 {
            let value: AnyValue = match value {
                Value::Text(text) => redact::line(text, self.addresses).into(),
                Value::Int(n) => (*n).into(),
                Value::Real(n) => (*n).into(),
                Value::Bool(b) => (*b).into(),
            };
            self.record.add_attribute(name.clone(), value);
        }
    }

    fn record_debug(&mut self, field: &Field, value: &dyn fmt::Debug) {
        self.record_str(field, &format!("{value:?}"));
    }
}
