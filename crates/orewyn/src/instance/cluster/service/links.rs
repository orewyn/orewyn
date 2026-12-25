//! The links of the game instances to a service instance.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use anyhow::Context as _;
use tokio::sync::{Semaphore, mpsc, watch};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use super::messages::{FromService, ToService};
use super::providers::{Calls, Request};
use super::storage::{ServiceStorage, WriteId};
use crate::instance::cluster::protocol::{CALLS, CLAIMS, OPEN_CALLS, WRITES, decode, encode};
use crate::net::link::{Incoming, Link, Listener};
use crate::plugin::host::MAX_CALL_BYTES;

/// The wait after a failed accept, such as when no file handle is free.
const ACCEPT_RETRY: Duration = Duration::from_millis(100);

/// How long a game instance that is not linked keeps its keys, from the end of
/// its last link or the start of the service: it may hold writes that have not
/// arrived. More than a dial that hangs and the longest wait between two dials.
const RELINK: Duration = Duration::from_secs(25);

/// The names of the linked game instances, one entry for each link.
pub(super) type Linked = watch::Sender<Vec<String>>;

/// What each link needs.
#[derive(Clone)]
pub(super) struct Held {
    pub(super) linked: Linked,
    pub(super) storage: Arc<dyn ServiceStorage>,
    pub(super) calls: Calls,
    started: Instant,
    /// When each game instance lost a link.
    lost: Arc<Mutex<BTreeMap<String, Instant>>>,
}

impl Held {
    pub(super) fn new(linked: Linked, storage: Arc<dyn ServiceStorage>, calls: Calls) -> Self {
        Self {
            linked,
            storage,
            calls,
            started: Instant::now(),
            lost: Arc::default(),
        }
    }

    /// Whether the hold of `game` may be taken over.
    fn gone(&self, game: &str) -> bool {
        let lost = self.lost.lock().unwrap_or_else(PoisonError::into_inner);
        let since = lost.get(game).unwrap_or(&self.started);
        since.elapsed() >= RELINK && !self.linked.borrow().iter().any(|name| name == game)
    }
}

pub(super) async fn accept(
    listener: Listener,
    held: Held,
    stop: CancellationToken,
    tasks: TaskTracker,
) {
    loop {
        let incoming = tokio::select! {
            () = stop.cancelled() => break,
            incoming = listener.accept() => incoming,
        };
        match incoming {
            Ok(incoming) => {
                let (held, stop) = (held.clone(), stop.clone());
                tasks.spawn(async move {
                    stop.run_until_cancelled(hold(incoming, held)).await;
                });
            }
            Err(e) => {
                tracing::warn!("accepting a link failed: {e}");
                tokio::time::sleep(ACCEPT_RETRY).await;
            }
        }
    }
}

/// Holds one link until the game instance ends it.
async fn hold(incoming: Incoming, held: Held) {
    let address = incoming.address();
    let link = match incoming.handshake().await {
        Ok(link) => link,
        // Debug: anyone who reaches the port can cause this as often as they like.
        Err(e) => return tracing::debug!(%address, "link refused: {e}"),
    };
    let game = link.peer().name.to_string();
    tracing::info!(%game, "game instance linked");
    held.linked.send_modify(|linked| linked.push(game.clone()));
    match serve(link, &game, &held).await {
        Ok(()) => tracing::info!(%game, "game instance unlinked"),
        Err(e) => tracing::warn!(%game, "link lost: {e:#}"),
    }
    // Noted before the name goes, so that no claim sees it gone without a time.
    held.lost
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .insert(game.clone(), Instant::now());
    held.linked.send_modify(|linked| {
        if let Some(at) = linked.iter().position(|name| *name == game) {
            linked.remove(at);
        }
    });
}

/// Answers one game instance. Its writes and claims are answered one at a
/// time and in their order, so that a claim sees the writes that were sent
/// before it, and its cluster calls go to the providers. A message that the
/// storage fails on ends the link, so that a write is sent again.
async fn serve(link: Link, game: &str, held: &Held) -> anyhow::Result<()> {
    let version = link.version();
    let (sender, mut receiver) = link.split();
    let (answers, mut answered) = mpsc::channel(OPEN_CALLS);
    let open = Arc::new(Semaphore::new(OPEN_CALLS));
    loop {
        let message = tokio::select! {
            message = receiver.recv() => message?,
            Some((answer, _place)) = answered.recv() => {
                sender.send(encode(&answer)?).await?;
                continue;
            }
        };
        let Some(message) = message else {
            return Ok(());
        };
        anyhow::ensure!(version >= WRITES, "unknown message");
        let answer = match decode(&message)? {
            ToService::Write {
                stream,
                seq,
                oldest,
                key,
                epoch,
                value,
            } => {
                // Under the name of the certificate, so that the copy of an
                // outbox file on another instance is a writer of its own.
                let writer = format!("{game}/{stream}");
                let id = WriteId {
                    writer: &writer,
                    seq,
                    oldest,
                };
                let written = if value.is_empty() {
                    held.storage.release(id, &key, epoch).await?
                } else {
                    held.storage.put(id, &key, epoch, &value).await?
                };
                FromService::Written { seq, written }
            }
            ToService::Claim { id, key } => {
                anyhow::ensure!(version >= CLAIMS, "unknown message");
                let gone = |holder: &str| held.gone(holder);
                let claim = held.storage.claim(&key, game, &gone).await?;
                FromService::Claimed { id, claim }
            }
            ToService::Call {
                id,
                contract,
                function,
                args,
            } => {
                anyhow::ensure!(version >= CALLS, "unknown message");
                let size = contract.len() + function.len() + args.len();
                anyhow::ensure!(size <= MAX_CALL_BYTES, "a call is too long");
                // A game instance keeps far fewer open than this.
                let place = Arc::clone(&open).try_acquire_owned();
                let place = place.context("too many calls are open")?;
                held.calls.submit(Request {
                    id,
                    contract,
                    function,
                    args,
                    answers: answers.clone(),
                    place,
                });
                continue;
            }
        };
        sender.send(encode(&answer)?).await?;
    }
}
