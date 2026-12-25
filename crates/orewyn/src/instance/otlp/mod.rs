//! Pushing telemetry to an OpenTelemetry collector: who we are, and the way
//! there over HTTP or gRPC.

mod clean;
mod client;
mod exporter;
mod pipeline;
mod records;
mod sampler;
mod ticks;

pub(crate) use exporter::metrics;
pub use pipeline::Export;

use opentelemetry::KeyValue;
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::resource::{EnvResourceDetector, TelemetryResourceDetector};

/// Which instance the telemetry is of. The variables `OTEL_SERVICE_NAME` and
/// `OTEL_RESOURCE_ATTRIBUTES` win.
pub(crate) fn resource(instance_name: &str) -> anyhow::Result<Resource> {
    let id = if instance_name.is_empty() {
        // The conventions ask for a random one where nothing names the instance.
        crate::instance::running::random_uuid()?.to_string()
    } else {
        instance_name.to_owned()
    };
    let named = std::env::var("OTEL_SERVICE_NAME").ok();
    Ok(Resource::builder_empty()
        .with_attributes([
            KeyValue::new("service.name", "orewyn"),
            KeyValue::new("service.version", env!("CARGO_PKG_VERSION")),
            KeyValue::new("service.instance.id", id),
        ])
        .with_detector(Box::new(EnvResourceDetector::new()))
        .with_detector(Box::new(TelemetryResourceDetector))
        .with_attributes(
            named
                .filter(|name| !name.is_empty())
                .map(|name| KeyValue::new("service.name", name)),
        )
        .build())
}
