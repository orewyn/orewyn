//! The meter provider of an instance: none unless the config asks for metrics,
//! and then one with a reader for each way out.

use std::net::SocketAddr;
use std::sync::Arc;

use crate::clock::{Clock as _, SystemClock};
use std::time::Duration;

use anyhow::Context as _;
use opentelemetry::metrics::{Meter, MeterProvider as _};
use opentelemetry_sdk::metrics::{PeriodicReader, SdkMeterProvider};
use prometheus::Registry;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use super::{http, observe};
use crate::config::Config;
use crate::instance::otlp;
use crate::kernel::KernelStats;
use crate::telemetry::Instruments;
use crate::telemetry::metrics::{self as names, Metric};

/// The longest that a stop waits for the last push.
const FLUSH: Duration = Duration::from_secs(5);

/// The metrics of one instance.
#[derive(Default)]
pub(crate) struct Metrics {
    provider: Option<SdkMeterProvider>,
    registry: Option<Registry>,
    address: Option<SocketAddr>,
    instruments: Instruments,
}

impl Metrics {
    /// Builds what the config turns on. It opens no connection yet.
    pub(crate) fn prepare(config: &Config) -> anyhow::Result<Self> {
        let pushed = config.otlp.metrics;
        if config.metrics.is_none() && !pushed {
            return Ok(Self::default());
        }
        let mut builder =
            SdkMeterProvider::builder().with_resource(otlp::resource(&config.instance_name)?);
        let registry = config.metrics.map(|_| Registry::new());
        if let Some(registry) = &registry {
            let exporter = opentelemetry_prometheus::exporter()
                .with_registry(registry.clone())
                .scope_info_enabled(false)
                .build()
                .context("the Prometheus endpoint")?;
            builder = builder.with_reader(exporter);
        }
        if pushed {
            let exporter = otlp::metrics(&config.otlp).context("pushing metrics over OTLP")?;
            builder = builder.with_reader(
                PeriodicReader::builder(exporter)
                    .with_interval(config.otlp.metrics_interval)
                    .build(),
            );
        }
        let provider = builder.build();
        let meter = provider.meter("orewyn");
        observe::process(&meter);
        Ok(Self {
            instruments: Instruments::new(&meter, Arc::new(|| SystemClock.now())),
            provider: Some(provider),
            registry,
            address: None,
        })
    }

    pub(crate) fn instruments(&self) -> Instruments {
        self.instruments.clone()
    }

    /// Measures a kernel that has worlds and players.
    pub(crate) fn of_worlds(&self, stats: &Arc<KernelStats>) {
        if let Some(meter) = self.meter() {
            observe::worlds(&meter, stats);
            self.of_plugins(stats);
        }
    }

    /// Measures the ticks and plugins of any kernel.
    pub(crate) fn of_plugins(&self, stats: &Arc<KernelStats>) {
        if let Some(meter) = self.meter() {
            observe::plugins(&meter, stats);
            stats.measure(self.instruments());
        }
    }

    /// Measures the players of a proxy.
    pub(crate) fn of_players(&self, read: impl Fn() -> usize + Send + Sync + 'static) {
        self.count(names::PLAYERS, read);
    }

    /// Measures how many other instances are linked.
    pub(crate) fn of_links(&self, read: impl Fn() -> usize + Send + Sync + 'static) {
        self.count(names::CLUSTER_LINKS, read);
    }

    fn count(&self, m: Metric, read: impl Fn() -> usize + Send + Sync + 'static) {
        if let Some(meter) = self.meter() {
            observe::count(&meter, m, read);
        }
    }

    fn meter(&self) -> Option<Meter> {
        self.provider.as_ref().map(|p| p.meter("orewyn"))
    }

    /// Serves the endpoint on a task of `tasks`.
    pub(crate) fn serve(
        &mut self,
        listener: Option<TcpListener>,
        stop: &CancellationToken,
        tasks: &TaskTracker,
    ) {
        let (Some(listener), Some(registry)) = (listener, self.registry.clone()) else {
            return;
        };
        let Ok(addr) = listener.local_addr() else {
            return;
        };
        self.address = Some(addr);
        tracing::info!(
            server.address = %addr.ip(),
            server.port = addr.port(),
            "serving metrics"
        );
        tasks.spawn(http::serve(listener, registry, stop.clone(), tasks.clone()));
    }

    /// Where the endpoint listens, when it is on.
    pub(crate) const fn address(&self) -> Option<SocketAddr> {
        self.address
    }

    /// Pushes what is left. A collector that is away costs [`FLUSH`] at most.
    pub(crate) async fn shutdown(&self) {
        let Some(provider) = self.provider.clone() else {
            return;
        };
        // It blocks on the exporter, whose requests run on this runtime.
        let last = tokio::task::spawn_blocking(move || provider.shutdown());
        match tokio::time::timeout(FLUSH, last).await {
            Ok(Ok(Ok(()))) => {}
            Ok(Ok(Err(e))) => {
                tracing::warn!(exception.message = %e, "the last metrics were not pushed");
            }
            Ok(Err(_)) | Err(_) => tracing::warn!("the last metrics were not pushed in time"),
        }
    }
}
