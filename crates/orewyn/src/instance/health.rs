//! How the instance is, told to whoever asks: `GET /live` and `GET /ready` for
//! an orchestrator or a load balancer
//! ([ADR-3749](../../../../docs/adr/ADR-3749-health-checks-have-a-listener-of-their-own.md)),
//! and systemd over its notify socket.
//!
//! It runs on a thread of its own, so that it answers while the worlds load and
//! while a stop saves them.

mod probe;
#[cfg(unix)]
mod systemd;
#[cfg(not(unix))]
#[path = "health/no_systemd.rs"]
mod systemd;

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
use crate::config::Config;
use crate::instance::http_endpoint;
use systemd::Systemd;

/// How often the tick loop is looked at.
const SAMPLE: Duration = Duration::from_millis(100);

/// What tells how an instance is, which runs only if the config turns the
/// health listener on or systemd asks.
pub(crate) struct Health(Option<Telling>);

/// The running thread. Dropping it, such as after a failed start, ends it.
struct Telling {
    address: Option<SocketAddr>,
    state: Arc<State>,
    systemd: Option<Arc<Systemd>>,
    stop: DropGuard,
    thread: JoinHandle<()>,
}

/// What the thread tells.
struct Told {
    listener: Option<std::net::TcpListener>,
    systemd: Option<Arc<Systemd>>,
    state: Arc<State>,
    hung_after: Duration,
}

impl Health {
    /// Starts the listener if the config turns it on, and the messages to
    /// systemd if it asks. Both say that the instance is starting until
    /// [`Health::started`].
    pub(crate) fn start(config: &Config, clock: Arc<dyn Clock>) -> anyhow::Result<Self> {
        let listener = config.health.listen.map(bind);
        let listener = listener.transpose()?;
        let systemd = Systemd::from_env().map(Arc::new);
        if listener.is_none() && systemd.is_none() {
            return Ok(Self(None));
        }
        let address = listener.as_ref().map(std::net::TcpListener::local_addr);
        let address = address.transpose()?;
        let state = Arc::new(State::default());
        let stop = CancellationToken::new();
        let told = Told {
            listener,
            systemd: systemd.clone(),
            state: Arc::clone(&state),
            hung_after: config.health.hung_after,
        };
        let cancelled = stop.clone();
        let thread = crate::kernel::spawn_thread("orewyn-health", move || {
            // Built and dropped here: a runtime cannot be dropped inside another.
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            match runtime {
                Ok(runtime) => runtime.block_on(run(told, cancelled, clock)),
                Err(e) => {
                    tracing::error!(exception.message = %e, "the health listener cannot start");
                }
            }
        })?;
        if let Some(address) = address {
            tracing::info!(
                server.address = %address.ip(),
                server.port = address.port(),
                "serving health checks"
            );
        }
        Ok(Self(Some(Telling {
            address,
            state,
            systemd,
            stop: stop.drop_guard(),
            thread,
        })))
    }

    pub(crate) fn address(&self) -> Option<SocketAddr> {
        self.0.as_ref().and_then(|telling| telling.address)
    }

    /// The start has ended: `probe` says from now on how the instance is.
    pub(crate) fn started(&self, probe: Probe) {
        if let Some(telling) = &self.0 {
            telling.state.started(probe);
        }
    }

    /// The instance stops, and is not ready again.
    pub(crate) fn stopping(&self) {
        if let Some(telling) = &self.0 {
            telling.state.stopping();
            if let Some(systemd) = &telling.systemd {
                systemd.stopping();
            }
        }
    }

    /// Ends the thread.
    pub(crate) fn shutdown(self) {
        let Some(telling) = self.0 else {
            return;
        };
        drop(telling.stop);
        if telling.thread.join().is_err() {
            tracing::warn!("the health listener ended with a panic");
        }
    }
}

fn bind(address: SocketAddr) -> anyhow::Result<std::net::TcpListener> {
    let listener = std::net::TcpListener::bind(address)
        .with_context(|| format!("binding the health listener to {address}"))?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

async fn run(told: Told, stop: CancellationToken, clock: Arc<dyn Clock>) {
    let state = &told.state;
    let serve = async {
        if let Some(listener) = told.listener {
            serve(listener, Arc::clone(state), stop.clone()).await;
        }
    };
    let report = async {
        if let Some(systemd) = &told.systemd {
            systemd.report(state, &stop, &*clock).await;
        }
    };
    let watch = async {
        let mut beat = None;
        while !stop.is_cancelled() {
            state.sample(&mut beat, told.hung_after, &*clock);
            clock::sleep(SAMPLE).await;
        }
    };
    tokio::join!(serve, report, watch);
}

async fn serve(listener: std::net::TcpListener, state: Arc<State>, stop: CancellationToken) {
    let listener = match tokio::net::TcpListener::from_std(listener) {
        Ok(listener) => listener,
        Err(e) => {
            tracing::error!(exception.message = %e, "the health listener cannot start");
            return;
        }
    };
    http_endpoint::serve(listener, stop, TaskTracker::new(), move |request| {
        probe::answer(request, Arc::clone(&state))
    })
    .await;
}
