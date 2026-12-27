//! Joins, leaves and what clients say of themselves, which share the presence queue.

use std::sync::PoisonError;
use std::sync::atomic::Ordering;
use std::sync::mpsc::TrySendError;

use uuid::Uuid;

use super::{EdgeEvent, EdgeLink};
use crate::model::client_info::ClientChange;

impl EdgeLink {
    /// Tells the kernel that a player's client changed. A player who has their share of
    /// the queue waiting loses the change, so that joins and leaves keep their places.
    pub fn client(&self, uuid: Uuid, change: ClientChange) {
        if !self.acts.changes.take(uuid) {
            tracing::debug!(
                user.id = %uuid,
                "a player's share of the presence queue is full; a client change was dropped"
            );
            return;
        }
        self.queue_change(uuid, change);
    }

    /// Queues a change as it is: a replayed one was taken in when it was recorded.
    pub(in crate::model) fn queue_change(&self, uuid: Uuid, change: ClientChange) {
        if !self.presence_event(EdgeEvent::Client { uuid, change }) {
            self.acts.changes.give_back([uuid]);
        }
    }

    /// Tells the kernel that a player left.
    pub fn left(&self, uuid: Uuid) {
        self.presence_event(EdgeEvent::Left { uuid });
    }

    /// Whether the queue took the event.
    pub(super) fn presence_event(&self, event: EdgeEvent) -> bool {
        let order = self.acts.order.lock();
        let order = order.unwrap_or_else(PoisonError::into_inner);
        // Counted first: a drain must not take an event that is not counted.
        self.acts.presence.fetch_add(1, Ordering::Release);
        let sent = self.presence.try_send(event);
        if sent.is_ok() {
            self.acts.sent.fetch_add(1, Ordering::Release);
        } else {
            self.acts.presence.fetch_sub(1, Ordering::Release);
        }
        drop(order);
        if matches!(sent, Err(TrySendError::Full(_))) && self.acts.changes.tell_full() {
            tracing::error!("the kernel did not take a player event; the player list may be wrong");
        }
        self.bell.notify_one();
        if let Some(reader) = self.acts.reader.get() {
            reader.unpark();
        }
        sent.is_ok()
    }
}
