//! Joins, leaves and what clients say of themselves, which share the presence queue.

use std::sync::PoisonError;
use std::sync::atomic::Ordering;
use std::sync::mpsc::TrySendError;

use uuid::Uuid;

#[cfg(feature = "harness")]
use super::Acts;
use super::{EdgeEvent, EdgeLink};
use crate::model::client_info::ClientChange;

#[cfg(feature = "harness")]
impl Acts {
    pub(super) fn note_gone(&self, uuid: Uuid, left: bool) {
        let mut gone = self.gone.lock().unwrap_or_else(PoisonError::into_inner);
        if left {
            gone.insert(uuid);
        } else {
            gone.remove(&uuid);
        }
    }
}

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
        // Noted after it is queued: who reads it finds the leave in the queue.
        #[cfg(feature = "harness")]
        self.acts.note_gone(uuid, true);
    }

    /// Whether the edge has told the kernel that the player left, and no join since.
    #[cfg(feature = "harness")]
    #[must_use]
    pub fn has_left(&self, uuid: Uuid) -> bool {
        let gone = self.acts.gone.lock();
        gone.unwrap_or_else(PoisonError::into_inner).contains(&uuid)
    }

    /// Whether the queue took the event, which the kernel needs for its player list.
    pub(in crate::model) fn presence_event(&self, event: EdgeEvent) -> bool {
        let sent = self.queue_event(event);
        if matches!(&sent, Err(e) if matches!(**e, TrySendError::Full(_)))
            && self.acts.changes.tell_full()
        {
            tracing::error!("the kernel did not take a player event; the player list may be wrong");
        }
        sent.is_ok()
    }

    /// The one way into the presence queue: the kernel tells the order of events and
    /// actions by the count of what was queued here.
    pub(in crate::model) fn queue_event(
        &self,
        event: EdgeEvent,
    ) -> Result<(), Box<TrySendError<EdgeEvent>>> {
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
        self.bell.notify_one();
        if let Some(reader) = self.acts.reader.get() {
            reader.unpark();
        }
        sent.map_err(Box::new)
    }
}
