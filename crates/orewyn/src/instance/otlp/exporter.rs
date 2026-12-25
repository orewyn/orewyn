//! The exporter of each signal, over HTTP or gRPC. They connect with the
//! first push.

use opentelemetry_otlp::tonic_types::transport::ClientTlsConfig;
use opentelemetry_otlp::{
    LogExporter, MetricExporter, Protocol, SpanExporter, WithExportConfig, WithHttpConfig,
    WithTonicConfig,
};

use super::client::Client;
use crate::config::{OtlpProtocol, OtlpSettings};

pub(crate) fn metrics(to: &OtlpSettings) -> anyhow::Result<MetricExporter> {
    protect_headers();
    let new = MetricExporter::builder();
    Ok(match to.protocol {
        OtlpProtocol::Http => http(new.with_http(), to, "metrics")?.build()?,
        OtlpProtocol::Grpc => grpc(new.with_tonic(), to).build()?,
    })
}

pub(super) fn spans(to: &OtlpSettings) -> anyhow::Result<SpanExporter> {
    protect_headers();
    let new = SpanExporter::builder();
    Ok(match to.protocol {
        OtlpProtocol::Http => http(new.with_http(), to, "traces")?.build()?,
        OtlpProtocol::Grpc => grpc(new.with_tonic(), to).build()?,
    })
}

pub(super) fn logs(to: &OtlpSettings) -> anyhow::Result<LogExporter> {
    protect_headers();
    let new = LogExporter::builder();
    Ok(match to.protocol {
        OtlpProtocol::Http => http(new.with_http(), to, "logs")?.build()?,
        OtlpProtocol::Grpc => grpc(new.with_tonic(), to).build()?,
    })
}

fn http<B>(exporter: B, to: &OtlpSettings, signal: &str) -> anyhow::Result<B>
where
    B: WithExportConfig + WithHttpConfig,
{
    let exporter = exporter
        .with_protocol(Protocol::HttpBinary)
        .with_http_client(Client::new()?);
    Ok(match &to.endpoint {
        // The path of one signal, as the variable `OTEL_EXPORTER_OTLP_ENDPOINT` gets it.
        Some(url) => exporter.with_endpoint(format!("{}/v1/{signal}", url.trim_end_matches('/'))),
        None => exporter,
    })
}

fn grpc<B>(exporter: B, to: &OtlpSettings) -> B
where
    B: WithExportConfig + WithTonicConfig,
{
    let exporter = exporter.with_tls_config(ClientTlsConfig::new().with_enabled_roots());
    match &to.endpoint {
        Some(url) => exporter.with_endpoint(url),
        None => exporter,
    }
}

/// The headers hold credentials, so no log line or crash report may.
fn protect_headers() {
    for name in [
        "OTEL_EXPORTER_OTLP_HEADERS",
        "OTEL_EXPORTER_OTLP_LOGS_HEADERS",
        "OTEL_EXPORTER_OTLP_METRICS_HEADERS",
        "OTEL_EXPORTER_OTLP_TRACES_HEADERS",
    ] {
        for pair in std::env::var(name).unwrap_or_default().split(',') {
            if let Some((_, value)) = pair.split_once('=') {
                crate::instance::redact::protect(value.trim());
            }
        }
    }
}
