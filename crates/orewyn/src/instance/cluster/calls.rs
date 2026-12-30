//! The cluster calls of the plugins of this instance: each goes over the link
//! to the service instance, or is answered here when there is none
//! ([ADR-0455](../../../../../docs/adr/ADR-0455-cluster-providers-run-on-the-service-instance.md)).

use crate::clock;
use std::collections::BTreeMap;
use std::time::Duration;

use tokio::sync::mpsc::Receiver;

use super::protocol::{CALLS, OPEN_CALLS, encode};
use super::service::messages::ToService;
use crate::model::{EdgeLink, HostReply};
use crate::net::link::LinkSender;
use crate::plugin::host::{ClusterCall, ClusterCalls, MAX_CALL_BYTES};
use orewyn_shared::world::cluster::{ClusterError, decode_answer, encode_answer};

/// The wait when the kernel's queue is full.
const FULL: Duration = Duration::from_millis(5);

/// The calls that the plugins made, and those that are on the way.
pub(in crate::instance) struct Calls {
    waiting: Receiver<ClusterCall>,
    kernel: EdgeLink,
    /// The calls on the link, by the number that names their answer.
    sent: BTreeMap<u64, HostReply>,
    next: u64,
}

impl Calls {
    /// The end that the plugin host takes, and the one that answers it.
    pub(in crate::instance) fn new(kernel: EdgeLink) -> (ClusterCalls, Self) {
        let (calls, waiting) = ClusterCalls::channel();
        let relay = Self {
            waiting,
            kernel,
            sent: BTreeMap::new(),
            next: 0,
        };
        (calls, relay)
    }

    /// The next call. Waits for ever once the plugin host is gone.
    pub(super) async fn recv(&mut self) -> ClusterCall {
        match self.waiting.recv().await {
            Some(call) => call,
            None => std::future::pending().await,
        }
    }

    /// Answers every call with `why`, until the plugin host is gone.
    pub(super) async fn refuse_all(mut self, why: &'static str) {
        while let Some(call) = self.waiting.recv().await {
            self.unavailable(call.reply, why).await;
        }
    }

    /// Does `work`, and answers the calls made meanwhile with `why`.
    pub(super) async fn refusing<T>(
        &mut self,
        why: &'static str,
        work: impl Future<Output = T>,
    ) -> T {
        tokio::pin!(work);
        loop {
            tokio::select! {
                done = &mut work => return done,
                call = self.recv() => self.unavailable(call.reply, why).await,
            }
        }
    }

    /// Tells the plugin that its call did not leave.
    pub(super) async fn unavailable(&self, reply: HostReply, why: &str) {
        let answer = Err(ClusterError::Unavailable(why.to_owned()));
        self.deliver(reply, encode_answer(&answer)).await;
    }

    /// Sends `call` over the link, or answers it here when the link cannot
    /// take it. Says whether the link still takes messages.
    pub(super) async fn forward(
        &mut self,
        call: ClusterCall,
        sender: &LinkSender,
    ) -> anyhow::Result<bool> {
        if sender.version() < CALLS {
            self.unavailable(call.reply, "the service instance is too old")
                .await;
            return Ok(true);
        }
        match self.sending(call).await {
            Some(message) => Ok(sender.send(encode(&message)?).await.is_ok()),
            None => Ok(true),
        }
    }

    /// The message that carries `call`, which now waits for its answer, or
    /// `None` when the link has as many open as it may: the caller is told.
    pub(super) async fn sending(&mut self, call: ClusterCall) -> Option<ToService> {
        if self.sent.len() >= OPEN_CALLS {
            let why = "too many calls of this instance wait for an answer";
            self.unavailable(call.reply, why).await;
            return None;
        }
        self.next += 1;
        self.sent.insert(self.next, call.reply);
        Some(ToService::Call {
            id: self.next,
            contract: call.contract,
            function: call.function,
            args: call.args,
        })
    }

    /// Gives a plugin what the service instance answered.
    pub(super) async fn answered(&mut self, id: u64, answer: Vec<u8>) {
        let Some(reply) = self.sent.remove(&id) else {
            return tracing::warn!(cluster.call.id = id, "an answer of no call was left out");
        };
        // The plugin reads it, and the recording keeps it.
        let answer = if answer.len() <= MAX_CALL_BYTES + 16 && decode_answer(&answer).is_some() {
            answer
        } else {
            let why = "the answer is not one".to_owned();
            encode_answer(&Err(ClusterError::Failed(why)))
        };
        self.deliver(reply, answer).await;
    }

    /// The link ended: the calls on it may or may not have run.
    pub(super) async fn lost(&mut self) {
        let why = "the link to the service instance ended before the answer".to_owned();
        let answer = encode_answer(&Err(ClusterError::Lost(why)));
        for reply in std::mem::take(&mut self.sent).into_values() {
            self.deliver(reply, answer.clone()).await;
        }
    }

    async fn deliver(&self, mut reply: HostReply, answer: Vec<u8>) {
        reply.bytes = answer;
        let mut reply = Box::new(reply);
        // A plugin waits for it, so a full queue is tried again.
        while let Err(back) = self.kernel.called(reply) {
            reply = back;
            clock::sleep(FULL).await;
        }
    }
}

/// The calls of a host that has no link to a service instance.
pub(super) fn refused(kernel: &EdgeLink, why: &'static str) -> ClusterCalls {
    let (calls, relay) = Calls::new(kernel.clone());
    tokio::runtime::Handle::current().spawn(relay.refuse_all(why));
    calls
}
