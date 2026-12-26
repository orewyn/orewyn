//! The game instance's part of the operators and bans that the cluster shares
//! ([ADR-0468](../../../../docs/adr/ADR-0468-the-cluster-shares-bans-and-operators.md)).

use std::sync::Arc;

use tokio::sync::mpsc;

use super::{Outbox, PlayerHolds};
use crate::model::access::{Access, SharedEntry};

/// The epoch of every write of an entry: none has a holder, the last write counts.
const EPOCH: u64 = 0;

/// Writes the entries that changes made here, in order.
pub(super) async fn forward(outbox: &Outbox, changes: &mut mpsc::Receiver<Vec<SharedEntry>>) {
    while let Some(entries) = changes.recv().await {
        write(outbox, entries).await;
    }
}

pub(super) async fn write(outbox: &Outbox, entries: Vec<SharedEntry>) {
    for (key, value) in entries {
        if let Err(e) = outbox.put(&key, EPOCH, &value).await {
            tracing::warn!(
                minecraft.access_list = key,
                exception.message = %format_args!("{e:#}"),
                "a change of an access list is not shared"
            );
        }
    }
}

/// Takes what the service instance sends over one link of its own accord.
pub(super) struct Incoming<'a> {
    access: &'a Arc<Access>,
    /// The players held here, if the instance takes any.
    players: Option<&'a PlayerHolds>,
    /// What the service instance had when the link began, until it has sent
    /// all of it: applied in one change.
    first: Option<Vec<SharedEntry>>,
}

impl<'a> Incoming<'a> {
    pub(super) const fn new(access: &'a Arc<Access>, players: Option<&'a PlayerHolds>) -> Self {
        let first = Some(Vec::new());
        Self {
            access,
            players,
            first,
        }
    }

    pub(super) fn wanted(&self, key: &str) {
        if let Some(players) = self.players {
            players.wanted(key);
        }
    }

    pub(super) fn entry(&mut self, key: String, value: Vec<u8>) {
        match &mut self.first {
            Some(first) => first.push((key, value)),
            None => self.access.take_shared(&[(key, value)]),
        }
    }

    /// The service instance has sent all it has: it gets what only this one
    /// has, such as the lists of a server that joins the cluster.
    pub(super) fn all_sent(&mut self) {
        let Some(first) = self.first.take() else {
            return;
        };
        self.access.take_shared(&first);
        let known = first.iter().map(|(key, _)| key.as_str()).collect();
        self.access.share_unshared(&known);
    }
}
