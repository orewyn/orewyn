//! The bounded channels between the edge and the kernel.
//!
//! The edge never blocks on the kernel: a full queue means the edge answers
//! with its defaults. The kernel drains the queues once for each tick.

use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel};
use std::time::Duration;

use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

use crate::profile::{ConnectionInfo, PlayerProfile};
use crate::status::{StatusDecision, StatusRequest};
use crate::world::PlayerCommand;

/// Commands the kernel may queue for one player before it drops the newest.
pub const COMMAND_QUEUE: usize = 256;

/// A change in who is playing.
#[derive(Debug)]
pub enum EdgeEvent {
    /// A player entered the play state.
    Joined {
        /// Who.
        profile: PlayerProfile,
        /// How they connected.
        connection: ConnectionInfo,
        /// Where the kernel sends what the player's client must show.
        commands: mpsc::Sender<PlayerCommand>,
    },
    /// A player left.
    Left {
        /// Who.
        uuid: Uuid,
    },
}

/// One status request waiting for plugin decisions.
#[derive(Debug)]
pub struct StatusEvent {
    /// The event input.
    pub request: StatusRequest,
    /// Where the decisions go. The edge may have stopped waiting.
    pub reply: oneshot::Sender<StatusDecision>,
}

/// The edge's end of the channels.
#[derive(Debug, Clone)]
pub struct EdgeLink {
    presence: SyncSender<EdgeEvent>,
    status: SyncSender<StatusEvent>,
    status_wait: Duration,
}

/// The kernel's end of the channels.
#[derive(Debug)]
pub struct EdgeEvents {
    presence: Receiver<EdgeEvent>,
    status: Receiver<StatusEvent>,
}

/// Makes both ends. `status_wait` is how long the edge waits for decisions.
#[must_use]
pub fn edge_channel(
    presence_capacity: usize,
    status_capacity: usize,
    status_wait: Duration,
) -> (EdgeLink, EdgeEvents) {
    let (presence_tx, presence_rx) = sync_channel(presence_capacity);
    let (status_tx, status_rx) = sync_channel(status_capacity);
    (
        EdgeLink {
            presence: presence_tx,
            status: status_tx,
            status_wait,
        },
        EdgeEvents {
            presence: presence_rx,
            status: status_rx,
        },
    )
}

impl EdgeLink {
    /// Tells the kernel that a player entered play. The edge reads what the
    /// kernel wants the client to show from the returned receiver.
    #[must_use]
    pub fn joined(
        &self,
        profile: PlayerProfile,
        connection: ConnectionInfo,
    ) -> mpsc::Receiver<PlayerCommand> {
        let (commands, rx) = mpsc::channel(COMMAND_QUEUE);
        self.presence_event(EdgeEvent::Joined {
            profile,
            connection,
            commands,
        });
        rx
    }

    /// Tells the kernel that a player left.
    pub fn left(&self, uuid: Uuid) {
        self.presence_event(EdgeEvent::Left { uuid });
    }

    fn presence_event(&self, event: EdgeEvent) {
        if let Err(TrySendError::Full(_)) = self.presence.try_send(event) {
            tracing::error!("the kernel did not take a player event; the player list may be wrong");
        }
    }

    /// Raises the status event and waits for the decisions. Returns no
    /// decisions when the queue is full, the kernel is gone or the wait is over.
    pub async fn status(&self, request: StatusRequest) -> StatusDecision {
        let (reply, answer) = oneshot::channel();
        match self.status.try_send(StatusEvent { request, reply }) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                tracing::warn!("the status queue is full; answering with the defaults");
                return StatusDecision::default();
            }
            Err(TrySendError::Disconnected(_)) => return StatusDecision::default(),
        }
        match tokio::time::timeout(self.status_wait, answer).await {
            Ok(Ok(decision)) => decision,
            Ok(Err(_)) | Err(_) => StatusDecision::default(),
        }
    }
}

impl EdgeEvents {
    /// Every player event queued since the last call, in order.
    #[must_use]
    pub fn drain_presence(&self) -> Vec<EdgeEvent> {
        drain(&self.presence, usize::MAX)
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
