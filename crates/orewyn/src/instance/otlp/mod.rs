//! Pushing telemetry to an OpenTelemetry collector: who we are, and the way
//! there over HTTP or gRPC.

mod client;

use opentelemetry::KeyValue;
use opentelemetry_otlp::tonic_types::transport::ClientTlsConfig;
use opentelemetry_otlp::{
    MetricExporter, Protocol, WithExportConfig as _, WithHttpConfig as _, WithTonicConfig as _,
};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::resource::{EnvResourceDetector, TelemetryResourceDetector};

use crate::config::{OtlpProtocol, OtlpSettings};
use client::Client;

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

/// The exporter of the metrics. It connects with the first push.
pub(crate) fn metrics(to: &OtlpSettings) -> anyhow::Result<MetricExporter> {
    protect_headers();
    match to.protocol {
        OtlpProtocol::Http => {
            let mut exporter = MetricExporter::builder()
                .with_http()
                .with_protocol(Protocol::HttpBinary)
                .with_http_client(Client::new()?);
            if let Some(url) = &to.endpoint {
                exporter = exporter.with_endpoint(signal(url, "metrics"));
            }
            Ok(exporter.build()?)
        }
        OtlpProtocol::Grpc => {
            let mut exporter = MetricExporter::builder()
                .with_tonic()
                .with_tls_config(ClientTlsConfig::new().with_enabled_roots());
            if let Some(url) = &to.endpoint {
                exporter = exporter.with_endpoint(url);
            }
            Ok(exporter.build()?)
        }
    }
}

/// The path of one signal, as the variable `OTEL_EXPORTER_OTLP_ENDPOINT` gets it.
fn signal(url: &str, name: &str) -> String {
    format!("{}/v1/{name}", url.trim_end_matches('/'))
}

/// The headers hold credentials, so no log line or crash report may.
fn protect_headers() {
    for name in [
        "OTEL_EXPORTER_OTLP_HEADERS",
        "OTEL_EXPORTER_OTLP_METRICS_HEADERS",
    ] {
        for pair in std::env::var(name).unwrap_or_default().split(',') {
            if let Some((_, value)) = pair.split_once('=') {
                crate::instance::redact::protect(value.trim());
            }
        }
    }
}
