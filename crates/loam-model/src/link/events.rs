//! The kernel's end of the queues.

use std::sync::mpsc::{Receiver, TryRecvError};

use super::{EdgeEvent, EdgeEvents, LoginEvent, StatusEvent};
use crate::action::Acted;

impl EdgeEvents {
    /// Up to `max` login events queued since the last call, in order.
    #[must_use]
    pub fn drain_login(&self, max: usize) -> Vec<LoginEvent> {
        drain(&self.login, max)
    }

    /// Every player event queued since the last call, in order.
    #[must_use]
    pub fn drain_presence(&self) -> Vec<EdgeEvent> {
        drain(&self.presence, usize::MAX)
    }

    /// Every client action queued since the last call, in order.
    #[must_use]
    pub fn drain_actions(&self) -> Vec<Acted> {
        drain(&self.actions, usize::MAX)
    }

    /// Up to `max` status events queued since the last call, in order.
    #[must_use]
    pub fn drain_status(&self, max: usize) -> Vec<StatusEvent> {
        drain(&self.status, max)
    }
}

fn drain<T>(rx: &Receiver<T>, max: usize) -> Vec<T> {
    let mut out = Vec::new();
    while out.len() < max {
        match rx.try_recv() {
            Ok(v) => out.push(v),
            Err(TryRecvError::Empty | TryRecvError::Disconnected) => break,
        }
    }
    out
}
