//! The kernel's end of the queues, and the events that wait for an answer.

use std::sync::mpsc::{Receiver, TryRecvError};

use tokio::sync::oneshot;

use super::{EdgeEvent, EdgeEvents};
use crate::model::action::Acted;
use crate::model::login::{LoginDecision, LoginRequest};
use crate::model::status::{StatusDecision, StatusRequest};

/// One status request waiting for plugin decisions.
#[derive(Debug)]
pub struct StatusEvent {
    /// The event input.
    pub request: StatusRequest,
    /// Where the decisions go. The edge may have stopped waiting.
    pub reply: oneshot::Sender<StatusDecision>,
}

/// One login waiting for plugin decisions.
#[derive(Debug)]
pub struct LoginEvent {
    /// The event input.
    pub request: LoginRequest,
    /// Where the answer goes. The edge may have stopped waiting.
    pub reply: oneshot::Sender<LoginDecision>,
}

impl EdgeEvents {
    /// Waits until the edge has queued something since the last wait. A reader
    /// that ticks does not need this; the link to another instance does.
    pub async fn ready(&mut self) {
        self.bell.notified().await;
    }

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
