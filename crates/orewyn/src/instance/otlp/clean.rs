//! Secrets and addresses leave the instance neither in a span nor in a log
//! record.

use std::borrow::Cow;
use std::time::Duration;

use opentelemetry::trace::Status;
use opentelemetry::{Array, KeyValue, StringValue, Value};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::error::OTelSdkResult;
use opentelemetry_sdk::trace::{SpanData, SpanExporter};

use crate::instance::redact;

/// An exporter that passes every string of a span through the redaction
/// module, on the thread that exports.
#[derive(Debug)]
pub(super) struct Clean<E> {
    pub(super) to: E,
    /// Whether player addresses stay (`log.player-addresses`).
    pub(super) addresses: bool,
}

impl<E> Clean<E> {
    fn string(&self, s: &str) -> StringValue {
        redact::line(s, self.addresses).into()
    }

    fn attributes(&self, all: &mut [KeyValue]) {
        for a in all {
            match &mut a.value {
                Value::String(s) => *s = self.string(s.as_str()),
                Value::Array(Array::String(list)) => {
                    for s in list {
                        *s = self.string(s.as_str());
                    }
                }
                _ => {}
            }
        }
    }

    fn span(&self, span: &mut SpanData) {
        self.attributes(&mut span.attributes);
        for event in &mut span.events.events {
            self.attributes(&mut event.attributes);
        }
        if let Status::Error { description } = &mut span.status {
            *description = Cow::Owned(redact::line(description, self.addresses));
        }
    }
}

impl<E: SpanExporter> SpanExporter for Clean<E> {
    async fn export(&self, mut batch: Vec<SpanData>) -> OTelSdkResult {
        for span in &mut batch {
            self.span(span);
        }
        self.to.export(batch).await
    }

    fn shutdown_with_timeout(&self, timeout: Duration) -> OTelSdkResult {
        self.to.shutdown_with_timeout(timeout)
    }

    fn force_flush(&self) -> OTelSdkResult {
        self.to.force_flush()
    }

    fn set_resource(&mut self, resource: &Resource) {
        self.to.set_resource(resource);
    }
}
