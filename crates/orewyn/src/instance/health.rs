//! The health listener: `GET /live` and `GET /ready`, for an orchestrator or a
//! load balancer
//! ([ADR-3749](../../../../docs/adr/ADR-3749-health-checks-have-a-listener-of-their-own.md)).
//!
//! It runs on a thread of its own, so that it answers while the worlds load and
//! while a stop saves them.

mod probe;

use std::net::SocketAddr;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::Duration;

use anyhow::Context as _;
use tokio_util::sync::{CancellationToken, DropGuard};
use tokio_util::task::TaskTracker;

pub(crate) use probe::Probe;
use probe::State;

use crate::clock::{self, Clock};
use crate::config::{Config, HealthSettings};
use crate::instance::http_endpoint;

/// How often the tick loop is looked at.
const SAMPLE: Duration = Duration::from_millis(100);

/// The health listener of an instance, which runs only if the config turns it on.
pub(crate) struct Health(Option<Listening>);

/// The running listener. Dropping it, such as after a failed start, ends it.
struct Listening {
    address: SocketAddr,
    state: Arc<State>,
    stop: DropGuard,
    thread: JoinHandle<()>,
}

impl Health {
    /// Starts the listener if the config turns it on, which answers that the
    /// instance is starting until [`Health::started`].
    pub(crate) fn start(config: &Config, clock: Arc<dyn Clock>) -> anyhow::Result<Self> {
        let Some(settings) = config.health else {
            return Ok(Self(None));
        };
        let listener = std::net::TcpListener::bind(settings.bind)
            .with_context(|| format!("binding the health listener to {}", settings.bind))?;
        listener.set_nonblocking(true)?;
        let address = listener.local_addr()?;
        let state = Arc::new(State::default());
        let stop = CancellationToken::new();
        let (shared, cancelled) = (Arc::clone(&state), stop.clone());
        let thread = crate::kernel::spawn_thread("orewyn-health", move || {
            // Built and dropped here: a runtime cannot be dropped inside another.
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            match runtime {
                Ok(runtime) => {
                    runtime.block_on(run(listener, settings, shared, cancelled, clock));
                }
                Err(e) => {
                    tracing::error!(exception.message = %e, "the health listener cannot start");
                }
            }
        })?;
        tracing::info!(
            server.address = %address.ip(),
            server.port = address.port(),
            "serving health checks"
        );
        Ok(Self(Some(Listening {
            address,
            state,
            stop: stop.drop_guard(),
            thread,
        })))
    }

    pub(crate) fn address(&self) -> Option<SocketAddr> {
        self.0.as_ref().map(|listening| listening.address)
    }

    /// The start has ended: `probe` says from now on how the instance is.
    pub(crate) fn started(&self, probe: Probe) {
        if let Some(listening) = &self.0 {
            listening.state.started(probe);
        }
    }

    /// The instance stops, and is not ready again.
    pub(crate) fn stopping(&self) {
        if let Some(listening) = &self.0 {
            listening.state.stopping();
        }
    }

    /// Closes the listener.
    pub(crate) fn shutdown(self) {
        let Some(listening) = self.0 else {
            return;
        };
        drop(listening.stop);
        if listening.thread.join().is_err() {
            tracing::warn!("the health listener ended with a panic");
        }
    }
}

async fn run(
    listener: std::net::TcpListener,
    settings: HealthSettings,
    state: Arc<State>,
    stop: CancellationToken,
    clock: Arc<dyn Clock>,
) {
    let listener = match tokio::net::TcpListener::from_std(listener) {
        Ok(listener) => listener,
        Err(e) => {
            tracing::error!(exception.message = %e, "the health listener cannot start");
            return;
        }
    };
    let shared = Arc::clone(&state);
    let serve = http_endpoint::serve(listener, stop.clone(), TaskTracker::new(), move |request| {
        probe::answer(request, Arc::clone(&shared))
    });
    let watch = async {
        let mut beat = None;
        while !stop.is_cancelled() {
            state.sample(&mut beat, settings.hung_after, &*clock);
            clock::sleep(SAMPLE).await;
        }
    };
    tokio::join!(serve, watch);
}
