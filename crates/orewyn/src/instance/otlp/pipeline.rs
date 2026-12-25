//! What the process sends besides metrics: its traces and its log. There is
//! one log for each process, so this belongs to the binary, not to an instance.

use std::time::Duration;

use opentelemetry::logs::LoggerProvider as _;
use opentelemetry::trace::TracerProvider as _;
use opentelemetry_sdk::error::OTelSdkResult;
use opentelemetry_sdk::logs::SdkLoggerProvider;
use opentelemetry_sdk::trace::{BatchSpanProcessor, SdkTracer, SdkTracerProvider};

use super::clean::Clean;
use super::records::Records;
use super::sampler::Share;
use super::ticks::SlowTicks;
use crate::config::OtlpSettings;

/// The longest that a stop waits for the last push.
const FLUSH: Duration = Duration::from_secs(5);

/// The exporters of the traces and the log; both may be off.
#[derive(Debug, Default)]
pub struct Export {
    traces: Option<SdkTracerProvider>,
    logs: Option<SdkLoggerProvider>,
    addresses: bool,
}

impl Export {
    /// Builds what the config turns on. It must run on a runtime, and opens
    /// no connection yet.
    ///
    /// # Errors
    ///
    /// Fails if an `OTEL_*` variable cannot be used.
    pub fn prepare(to: &OtlpSettings, instance: &str, addresses: bool) -> anyhow::Result<Self> {
        let mut export = Self {
            addresses,
            ..Self::default()
        };
        if !to.traces && !to.logs {
            return Ok(export);
        }
        let resource = super::resource(instance)?;
        if to.traces {
            let exporter = Clean {
                to: super::exporter::spans(to)?,
                addresses,
            };
            let batches = BatchSpanProcessor::builder(exporter).build();
            let provider = SdkTracerProvider::builder()
                .with_resource(resource.clone())
                .with_sampler(Share(to.traces_sample_ratio))
                .with_span_processor(SlowTicks::new(batches, to.slow_tick))
                .build();
            export.traces = Some(provider);
        }
        if to.logs {
            let provider = SdkLoggerProvider::builder()
                .with_resource(resource)
                .with_batch_exporter(super::exporter::logs(to)?)
                .build();
            export.logs = Some(provider);
        }
        Ok(export)
    }

    /// Makes the spans, when traces are on.
    pub(crate) fn tracer(&self) -> Option<SdkTracer> {
        self.traces.as_ref().map(|p| p.tracer("orewyn"))
    }

    /// Takes the log lines, when the log is exported.
    pub(crate) fn records(&self) -> Option<Records> {
        self.logs.as_ref().map(|p| Records {
            logger: p.logger("orewyn"),
            addresses: self.addresses,
        })
    }

    /// Sends what is left. A collector that is away costs [`FLUSH`] at most.
    pub async fn shutdown(&self) {
        let (traces, logs) = (self.traces.clone(), self.logs.clone());
        if traces.is_none() && logs.is_none() {
            return;
        }
        let last = tokio::task::spawn_blocking(move || -> OTelSdkResult {
            let spans = traces.map_or(Ok(()), |p| p.shutdown());
            logs.map_or(Ok(()), |p| p.shutdown()).and(spans)
        });
        let sent = tokio::time::timeout(FLUSH, last).await;
        if !matches!(sent, Ok(Ok(Ok(())))) {
            tracing::warn!("the last traces or log records were not pushed");
        }
    }
}
