//! Claims of keys. A claim is not kept: it is answered over the link that is up,
//! or it fails. It is sent after the writes that waited when it was asked, so
//! that it sees them.

use std::collections::VecDeque;
use std::sync::atomic::Ordering;
use std::time::Duration;

use anyhow::{Context as _, ensure};
use tokio::sync::oneshot;

use super::{Outbox, check_key};
use crate::instance::cluster::protocol::{CLAIMS, encode};
use crate::instance::cluster::service::Claim;
use crate::instance::cluster::service::messages::ToService;
use crate::net::link::LinkSender;
use crate::telemetry::context;

/// The most claims that wait for the sender.
pub(super) const WAITING: usize = 256;

/// How long a claim waits for its answer.
const WAIT: Duration = Duration::from_secs(10);

/// A claim on its way to the sender.
pub(super) struct Request {
    key: String,
    join: bool,
    /// The `traceparent` of what the claim is made for.
    trace: Option<String>,
    /// The last write that was kept before the claim.
    after: u64,
    answer: oneshot::Sender<Claim>,
}

impl Outbox {
    /// Claims a key of the service instance, as
    /// [`ServiceStorage::claim`](crate::instance::ServiceStorage::claim) does,
    /// after the writes that wait.
    ///
    /// # Errors
    ///
    /// The service instance is away, too old, or did not answer in time, or
    /// the key is empty or too long. The claim may have been made without this
    /// instance knowing it: claim again, then release, or the key stays held.
    pub async fn claim(&self, key: &str) -> anyhow::Result<Claim> {
        self.ask(key, false).await
    }

    /// [`Self::claim`] for a player who waits to join: the service instance
    /// tells whoever holds the key to give it up.
    pub(in crate::instance::cluster) async fn claim_to_join(
        &self,
        key: &str,
    ) -> anyhow::Result<Claim> {
        self.ask(key, true).await
    }

    async fn ask(&self, key: &str, join: bool) -> anyhow::Result<Claim> {
        check_key(key)?;
        ensure!(
            self.0.linked.load(Ordering::Acquire),
            "the service instance is away"
        );
        let (answer, receiver) = oneshot::channel();
        let after = self.0.state.lock().await.last;
        let request = Request {
            key: key.to_owned(),
            join,
            trace: context::of(&tracing::Span::current()),
            after,
            answer,
        };
        let asked = async {
            self.0.claims.send(request).await.ok()?;
            receiver.await.ok()
        };
        let answer = tokio::select! {
            answer = tokio::time::timeout(WAIT, asked) => answer.ok(),
            () = self.0.stopped.cancelled() => None,
        };
        answer
            .flatten()
            .context("the service instance did not answer the claim")
    }
}

/// The claims of one link: those that wait for writes, and the one that is
/// sent. An answer can be as large as a value, so one claim is on the way at
/// once, and no write is sent meanwhile: else both sides could wait to send.
#[derive(Default)]
pub(super) struct Claims {
    queued: VecDeque<Request>,
    sent: Option<(u64, Request)>,
    next: u64,
}

impl Claims {
    pub(super) fn queue(&mut self, request: Request) {
        self.queued.push_back(request);
    }

    /// Whether no claim is on the way, so writes may go.
    pub(super) const fn idle(&self) -> bool {
        self.sent.is_none()
    }

    /// Sends the next claim if its writes are sent: those up to `last`, or all
    /// if nothing is left to send. `false` if the link takes no more.
    pub(super) async fn send(
        &mut self,
        sender: &LinkSender,
        last: u64,
        drained: bool,
    ) -> anyhow::Result<bool> {
        while self.idle() {
            let ready = |r: &mut Request| drained || r.after <= last;
            let Some(request) = self.queued.pop_front_if(ready) else {
                break;
            };
            // A caller that gave up takes no key, and an old service has none.
            if request.answer.is_closed() || sender.version() < CLAIMS {
                continue;
            }
            self.next += 1;
            let claim = ToService::Claim {
                id: self.next,
                key: request.key.clone(),
                join: request.join,
                trace: request.trace.clone(),
            };
            self.sent = Some((self.next, request));
            if sender.send(encode(&claim)?).await.is_err() {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Passes an answer on. A key taken for a caller that has given up is
    /// released, or nobody would.
    pub(super) async fn answered(
        &mut self,
        outbox: &Outbox,
        id: u64,
        claim: Claim,
    ) -> anyhow::Result<()> {
        let Some((_, request)) = self.sent.take_if(|(sent, _)| *sent == id) else {
            return Ok(());
        };
        if let Err(Claim::Taken { epoch, .. }) = request.answer.send(claim) {
            drop(outbox.release(&request.key, epoch).await?);
        }
        Ok(())
    }
}
