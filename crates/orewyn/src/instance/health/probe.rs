//! What the two paths answer.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use tokio::runtime::Handle;

use crate::clock::Clock;
use crate::instance::cluster::ServiceStorage;
use crate::instance::http_endpoint::Response;
use crate::kernel::{KernelStats, Life};

/// How long readiness waits for the storage of a service instance.
const STORAGE_WAIT: Duration = Duration::from_secs(2);

/// What says how a started instance is.
pub(crate) enum Probe {
    /// A standalone or game instance: its tick loop.
    Ticks(Arc<KernelStats>),
    /// A proxy: whether some game instance can take a player.
    Proxy(Box<dyn Fn() -> bool + Send + Sync>),
    /// A service instance: its storage, asked on the runtime of the instance.
    Storage(Arc<dyn ServiceStorage>, Handle),
}

#[derive(Default)]
pub(super) struct State {
    probe: OnceLock<Probe>,
    stopping: AtomicBool,
    hung: AtomicBool,
}

impl State {
    pub(super) fn started(&self, probe: Probe) {
        // An instance starts once.
        let _ = self.probe.set(probe);
    }

    pub(super) fn stopping(&self) {
        self.stopping.store(true, Ordering::SeqCst);
    }

    pub(super) fn is_stopping(&self) -> bool {
        self.stopping.load(Ordering::SeqCst)
    }

    /// Whether the start has ended.
    pub(super) fn has_started(&self) -> bool {
        self.probe.get().is_some()
    }

    /// Notes whether the tick loop has not turned for longer than `limit`.
    /// `beat` is its last turn and when that was first seen.
    pub(super) fn sample(
        &self,
        beat: &mut Option<(u64, Instant)>,
        limit: Duration,
        clock: &dyn Clock,
    ) {
        let Some(Probe::Ticks(stats)) = self.probe.get() else {
            return;
        };
        let now = stats.liveness.beats();
        let since = match *beat {
            Some((seen, since)) if seen == now => since,
            _ => clock.now(),
        };
        *beat = Some((now, since));
        let hung = stats.liveness.life() == Life::Running && clock.since(since) > limit;
        self.hung.store(hung, Ordering::SeqCst);
    }

    /// Why the process should be restarted, if it should.
    pub(super) fn dead(&self) -> Option<&'static str> {
        if self.hung.load(Ordering::SeqCst) {
            return Some("tick hung");
        }
        let Some(Probe::Ticks(stats)) = self.probe.get() else {
            return None;
        };
        // While it saves after a panic it is left alone.
        (stats.liveness.life() == Life::EndedAfterPanic).then_some("tick loop ended")
    }

    /// Why it takes no players, if it takes none.
    pub(super) async fn unready(&self) -> Option<&'static str> {
        if self.is_stopping() {
            return Some("stopping");
        }
        match self.probe.get() {
            None => Some("starting"),
            Some(Probe::Ticks(stats)) => self
                .dead()
                .or_else(|| (stats.liveness.life() != Life::Running).then_some("stopping")),
            Some(Probe::Proxy(takes_players)) => (!takes_players()).then_some("no game instance"),
            Some(Probe::Storage(storage, runtime)) => {
                let storage = Arc::clone(storage);
                let mut read = runtime.spawn(async move { storage.get("health").await.is_ok() });
                let answered = tokio::time::timeout(STORAGE_WAIT, &mut read).await;
                read.abort();
                (!matches!(answered, Ok(Ok(true)))).then_some("storage does not answer")
            }
        }
    }
}

pub(super) async fn answer(request: Vec<u8>, state: Arc<State>) -> Response {
    let problem = if request.starts_with(b"GET /live ") {
        state.dead()
    } else if request.starts_with(b"GET /ready ") {
        state.unready().await
    } else {
        return Response::text("404 Not Found", "only /live and /ready are served\n");
    };
    match problem {
        None => Response::text("200 OK", "ok\n"),
        Some(why) => Response::text("503 Service Unavailable", format!("{why}\n")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::ServiceSettings;
    use crate::instance::cluster::open_service_storage;

    #[tokio::test(flavor = "multi_thread")]
    async fn a_service_instance_is_ready_while_its_storage_answers() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let settings = ServiceSettings {
            storage: "sqlite:storage".to_owned(),
            path: dir.path().join("service.db"),
        };
        let storage = open_service_storage(&settings).await?;
        let state = State::default();
        let runtime = Handle::current();
        state.started(Probe::Storage(Arc::clone(&storage), runtime));
        anyhow::ensure!(state.unready().await.is_none(), "not ready");
        storage.close().await?;
        let closed = state.unready().await;
        anyhow::ensure!(
            closed == Some("storage does not answer"),
            "ready: {closed:?}"
        );
        anyhow::ensure!(state.dead().is_none(), "not alive");
        Ok(())
    }
}
