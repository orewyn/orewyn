//! The providers of the cluster-scope contracts: the plugins of the role
//! `service`, and the thread that runs the calls of the game instances
//! ([ADR-0455](../../../../../docs/adr/ADR-0455-cluster-providers-run-on-the-service-instance.md)).

use std::sync::Arc;

use tokio::sync::{OwnedSemaphorePermit, mpsc};
use tokio_util::task::TaskTracker;

use super::messages::FromService;
use crate::config::Config;
use crate::instance::cluster::plugins;
use crate::instance::metrics::Metrics;
use crate::kernel::Registry;
use crate::model::EdgeLink;
use crate::plugin::host::{Host, serve_cluster_call};
use orewyn_shared::world::cluster::{ClusterAnswer, ClusterError, encode_answer};

/// The calls of all links that wait for the providers at once.
const QUEUE: usize = 1024;

/// One call of a game instance.
pub(super) struct Request {
    pub(super) id: u64,
    pub(super) contract: String,
    pub(super) function: String,
    pub(super) args: Vec<u8>,
    /// Where its answer goes, with the call's place among those of its link.
    pub(super) answers: mpsc::Sender<(FromService, OwnedSemaphorePermit)>,
    pub(super) place: OwnedSemaphorePermit,
}

/// The way to the providers.
#[derive(Clone)]
pub(super) struct Calls(mpsc::Sender<Request>);

impl Calls {
    /// Queues one call, and answers it at once when too many wait.
    pub(super) fn submit(&self, request: Request) {
        if let Err(e) = self.0.try_send(request) {
            let why = "too many calls wait at the service instance".to_owned();
            answer(e.into_inner(), &Err(ClusterError::Unavailable(why)));
        }
    }
}

fn answer(request: Request, result: &ClusterAnswer) {
    let message = FromService::Answered {
        id: request.id,
        answer: encode_answer(result),
    };
    // A link that is gone has told its plugins that the answer is lost.
    // The queue holds as many as the link may have open, so there is room.
    drop(request.answers.try_send((message, request.place)));
}

/// Loads the plugins of the role `service` and runs their calls, one at a time.
pub(super) fn start(
    config: &Config,
    metrics: &Metrics,
    tasks: &TaskTracker,
) -> anyhow::Result<(Host, Calls)> {
    let (host, kernel) =
        crate::instance::running::off_the_runtime(|| plugins::start(config, metrics))?;
    let (calls, waiting) = mpsc::channel(QUEUE);
    tasks.spawn(run(waiting, host.registry(), kernel));
    Ok((host, Calls(calls)))
}

/// Ends when every [`Calls`] is gone. `kernel` stays open so long: the replies
/// of the host services come through it.
async fn run(mut waiting: mpsc::Receiver<Request>, registry: Arc<Registry>, _kernel: EdgeLink) {
    while let Some(request) = waiting.recv().await {
        // Nobody waits for it, and a stop must not wait for all that do not.
        if request.answers.is_closed() {
            continue;
        }
        let registry = Arc::clone(&registry);
        // A call may run up to the hard deadline of its provider.
        let done = tokio::task::spawn_blocking(move || {
            let result = serve_cluster_call(
                &registry,
                &request.contract,
                &request.function,
                &request.args,
            );
            answer(request, &result);
        });
        if let Err(e) = done.await {
            tracing::error!(exception.message = %e, "a cluster call failed");
        }
    }
}
