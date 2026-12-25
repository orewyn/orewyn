//! The `[otlp]` table: pushing telemetry to an OpenTelemetry collector. All of
//! it is off by default
//! ([telemetry](../../../../docs/design/telemetry.md)).

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::config::Key;
use crate::config::plugins::bad;
use crate::config::settings::ConfigError;

/// The `[otlp]` table as written.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields, default)]
pub struct OtlpFile {
    /// Push the log.
    pub logs: bool,
    /// Push the metrics.
    pub metrics: bool,
    /// Push the traces.
    pub traces: bool,
    /// The collector; empty for the environment or localhost.
    pub endpoint: String,
    /// `http` or `grpc`.
    pub protocol: String,
    /// Milliseconds between two pushes of the metrics.
    pub metrics_interval_ms: u64,
    /// The share of the operations that are traced, 0 to 1.
    pub traces_sample_ratio: f64,
    /// A tick that takes this long is traced.
    pub slow_tick_ms: u64,
}

impl Default for OtlpFile {
    fn default() -> Self {
        Self {
            logs: false,
            metrics: false,
            traces: false,
            endpoint: String::new(),
            protocol: "http".to_owned(),
            metrics_interval_ms: 60_000,
            traces_sample_ratio: 1.0,
            slow_tick_ms: 50,
        }
    }
}

/// How telemetry goes to the collector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OtlpProtocol {
    /// Protobuf over HTTP.
    Http,
    /// gRPC.
    Grpc,
}

/// Where telemetry is pushed, and which.
#[derive(Debug, Clone, PartialEq)]
pub struct OtlpSettings {
    /// Whether the log is pushed.
    pub logs: bool,
    /// Whether metrics are pushed.
    pub metrics: bool,
    /// Whether traces are pushed.
    pub traces: bool,
    /// The collector; `None` for the environment or localhost.
    pub endpoint: Option<String>,
    /// How it is reached.
    pub protocol: OtlpProtocol,
    /// Time between two pushes of the metrics.
    pub metrics_interval: Duration,
    /// The share of the operations that are traced, 0 to 1.
    pub traces_sample_ratio: f64,
    /// A tick that takes this long is traced.
    pub slow_tick: Duration,
}

/// Shorter, and the instance is busy with telling how it is.
const MIN_INTERVAL_MS: u64 = 1000;

pub(crate) fn settings(f: OtlpFile) -> Result<OtlpSettings, ConfigError> {
    let protocol = match f.protocol.as_str() {
        "http" => OtlpProtocol::Http,
        "grpc" => OtlpProtocol::Grpc,
        other => {
            let why = format!("`{other}` is not http or grpc");
            return Err(bad("otlp.protocol", &why));
        }
    };
    if f.metrics_interval_ms < MIN_INTERVAL_MS {
        let why = format!("must be at least {MIN_INTERVAL_MS}");
        return Err(bad("otlp.metrics-interval-ms", &why));
    }
    if !(0.0..=1.0).contains(&f.traces_sample_ratio) {
        return Err(bad("otlp.traces-sample-ratio", "must be from 0 to 1"));
    }
    Ok(OtlpSettings {
        logs: f.logs,
        metrics: f.metrics,
        traces: f.traces,
        traces_sample_ratio: f.traces_sample_ratio,
        slow_tick: Duration::from_millis(f.slow_tick_ms),
        endpoint: endpoint(f.endpoint)?,
        protocol,
        metrics_interval: Duration::from_millis(f.metrics_interval_ms),
    })
}

fn endpoint(url: String) -> Result<Option<String>, ConfigError> {
    if url.is_empty() {
        return Ok(None);
    }
    let refuse = |why: &str| Err(bad("otlp.endpoint", why));
    let Some(rest) = url
        .strip_prefix("http://")
        .or_else(|| url.strip_prefix("https://"))
    else {
        return refuse("must start with http:// or https://");
    };
    // The config is in crash reports and support requests; the environment is not.
    if rest.split('/').next().unwrap_or_default().contains('@') || rest.contains('?') {
        return refuse(
            "must have no user, password or query: put credentials in the variable OTEL_EXPORTER_OTLP_HEADERS",
        );
    }
    Ok(Some(url))
}

/// The keys of the table.
pub(crate) const KEYS: &[Key] = &[
    Key {
        name: "otlp.metrics",
        doc: "Push the metrics to an OpenTelemetry collector. The Prometheus endpoint (`metrics.enabled`) can be on at the same time. See [the telemetry guide](../guides/telemetry.md).",
    },
    Key {
        name: "otlp.endpoint",
        doc: "URL of the collector, such as `https://collector.example:4318`; `/v1/metrics` is added for `http`. Empty takes the variable `OTEL_EXPORTER_OTLP_ENDPOINT`, or else `http://localhost:4318` (`http`) or `http://localhost:4317` (`grpc`). Credentials go into the variable `OTEL_EXPORTER_OTLP_HEADERS`, never here.",
    },
    Key {
        name: "otlp.protocol",
        doc: "`http` (protobuf over HTTP) or `grpc`.",
    },
    Key {
        name: "otlp.metrics-interval-ms",
        doc: "Milliseconds between two pushes of the metrics. At least 1000.",
    },
    Key {
        name: "otlp.logs",
        doc: "Push the log to the collector, with the levels of `[log]`. The console and the files go on.",
    },
    Key {
        name: "otlp.traces",
        doc: "Push traces to the collector: logins, commands, saves, reloads, requests and slow ticks. See [the list of spans](telemetry.md#spans).",
    },
    Key {
        name: "otlp.traces-sample-ratio",
        doc: "The share of the operations that are traced, from 0 to 1. Slow ticks are always traced.",
    },
    Key {
        name: "otlp.slow-tick-ms",
        doc: "A tick is traced when it takes at least this many milliseconds; 0 traces all 20 a second.",
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_do_not_belong_in_the_endpoint() {
        for bad in [
            "collector:4318",
            "http://user:pass@collector:4318",
            "https://collector/?key=1",
        ] {
            assert!(endpoint(bad.to_owned()).is_err(), "{bad}");
        }
        for good in ["", "http://localhost:4318", "https://c.example/otlp"] {
            assert!(endpoint(good.to_owned()).is_ok(), "{good}");
        }
    }
}
