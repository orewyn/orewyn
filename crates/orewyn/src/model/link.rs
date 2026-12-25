//! The bounded channels between the edge and the kernel.
//!
//! The edge never blocks on the kernel: a full queue means the edge answers
//! with its defaults. The kernel drains the queues once for each tick.

mod console;
mod cookies;
mod events;
mod listing;
mod login;
mod meter;

pub use events::{EdgeEvent, LoginEvent, StatusEvent};
pub use meter::Meter;
use meter::Meters;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::time::Duration;

use tokio::sync::{Notify, mpsc, oneshot};
use uuid::Uuid;

use crate::model::action::Acted;
use crate::model::client_info::ClientChange;
use crate::model::profile::{ConnectionInfo, PlayerProfile};
use crate::model::status::{StatusDecision, StatusRequest};
use crate::model::world::PlayerCommand;

/// Commands the kernel may queue for one player before it drops the newest.
pub const COMMAND_QUEUE: usize = 256;

/// Queued client actions for each place in the presence queue. A client sends
/// about one a tick, so the queue holds a few ticks of a full instance.
const ACTIONS_PER_PLAYER: usize = 4;

/// The edge's end of the channels.
#[derive(Debug, Clone)]
pub struct EdgeLink {
    pub(crate) presence: SyncSender<EdgeEvent>,
    pub(crate) status: SyncSender<StatusEvent>,
    pub(crate) login: SyncSender<LoginEvent>,
    actions: SyncSender<Acted>,
    status_wait: Duration,
    said: cookies::Said,
    meters: Meters,
    pub(crate) bell: Bell,
}

/// The kernel's end of the channels.
#[derive(Debug)]
pub struct EdgeEvents {
    presence: Receiver<EdgeEvent>,
    status: Receiver<StatusEvent>,
    login: Receiver<LoginEvent>,
    actions: Receiver<Acted>,
    said: cookies::Said,
    meters: Meters,
    bell: Bell,
}

/// Rung by the edge when it queues something, for a reader that does not tick.
type Bell = Arc<Notify>;

/// Makes both ends. `status_wait` is how long the edge waits for decisions.
#[must_use]
pub fn edge_channel(
    presence_capacity: usize,
    status_capacity: usize,
    status_wait: Duration,
) -> (EdgeLink, EdgeEvents) {
    let (presence_tx, presence_rx) = sync_channel(presence_capacity);
    let (status_tx, status_rx) = sync_channel(status_capacity);
    let (login_tx, login_rx) = sync_channel(status_capacity);
    let (actions_tx, actions_rx) =
        sync_channel(presence_capacity.saturating_mul(ACTIONS_PER_PLAYER));
    let said = cookies::Said::default();
    let bell = Bell::default();
    let meters = Meters::default();
    (
        EdgeLink {
            presence: presence_tx,
            status: status_tx,
            login: login_tx,
            actions: actions_tx,
            status_wait,
            said: said.clone(),
            meters: meters.clone(),
            bell: Arc::clone(&bell),
        },
        EdgeEvents {
            presence: presence_rx,
            status: status_rx,
            login: login_rx,
            actions: actions_rx,
            said,
            meters,
            bell,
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
        self.joined_with(profile, connection, None)
    }

    /// Like [`EdgeLink::joined`], with saved player data that a recording kept.
    #[must_use]
    pub fn joined_with(
        &self,
        profile: PlayerProfile,
        connection: ConnectionInfo,
        saved: Option<crate::model::player_data::SavedPlayer>,
    ) -> mpsc::Receiver<PlayerCommand> {
        let (commands, rx) = mpsc::channel(COMMAND_QUEUE);
        self.presence_event(EdgeEvent::Joined {
            profile,
            connection,
            saved: saved.map(Box::new),
            commands,
        });
        rx
    }

    /// Tells the kernel what a player's client did, in packet order. The edge
    /// never blocks: a full queue drops the action.
    pub fn acted(&self, acted: Acted) {
        if let Err(TrySendError::Full(_)) = self.actions.try_send(acted) {
            tracing::warn!("the client action queue is full; an action was dropped");
        }
        self.bell.notify_one();
    }

    /// The counts of a player who entered play.
    #[must_use]
    pub fn meter(&self, uuid: Uuid) -> Meter {
        self.meters.open(uuid)
    }

    /// Tells the kernel that a player's client changed.
    pub fn client(&self, uuid: Uuid, change: ClientChange) {
        self.presence_event(EdgeEvent::Client { uuid, change });
    }

    /// Tells the kernel that a player left.
    pub fn left(&self, uuid: Uuid) {
        self.presence_event(EdgeEvent::Left { uuid });
    }

    fn presence_event(&self, event: EdgeEvent) {
        if let Err(TrySendError::Full(_)) = self.presence.try_send(event) {
            tracing::error!("the kernel did not take a player event; the player list may be wrong");
        }
        self.bell.notify_one();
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
        self.bell.notify_one();
        match tokio::time::timeout(self.status_wait, answer).await {
            Ok(Ok(decision)) => decision,
            Ok(Err(_)) | Err(_) => StatusDecision::default(),
        }
    }
}
