//! The bounded channels between the edge and the kernel.
//!
//! The edge never blocks on the kernel: a full queue means the edge answers
//! with its defaults. The kernel drains the queues once for each tick.

use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel};
use std::time::Duration;

use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

use crate::action::Acted;
use crate::client_info::ClientChange;
use crate::login::{LoginDecision, LoginRequest};
use crate::profile::{ConnectionInfo, PlayerProfile};
use crate::status::{StatusDecision, StatusRequest};
use crate::text::Text;
use crate::world::PlayerCommand;

/// Commands the kernel may queue for one player before it drops the newest.
pub const COMMAND_QUEUE: usize = 256;

/// How much longer than a status ping a login waits for its answer. A login
/// that gets no answer is refused, so a slow tick must not be enough.
const LOGIN_SLACK: Duration = Duration::from_secs(2);

/// Queued client actions for each place in the presence queue. A client sends
/// about one a tick, so the queue holds a few ticks of a full instance.
const ACTIONS_PER_PLAYER: usize = 4;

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
    /// A player's client changed in play.
    Client {
        /// Who.
        uuid: Uuid,
        /// What changed.
        change: ClientChange,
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

/// One login waiting for plugin decisions.
#[derive(Debug)]
pub struct LoginEvent {
    /// The event input.
    pub request: LoginRequest,
    /// Where the answer goes. The edge may have stopped waiting.
    pub reply: oneshot::Sender<LoginDecision>,
}

/// The edge's end of the channels.
#[derive(Debug, Clone)]
pub struct EdgeLink {
    presence: SyncSender<EdgeEvent>,
    pub(crate) status: SyncSender<StatusEvent>,
    pub(crate) login: SyncSender<LoginEvent>,
    actions: SyncSender<Acted>,
    status_wait: Duration,
}

/// The kernel's end of the channels.
#[derive(Debug)]
pub struct EdgeEvents {
    presence: Receiver<EdgeEvent>,
    status: Receiver<StatusEvent>,
    login: Receiver<LoginEvent>,
    actions: Receiver<Acted>,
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
    let (login_tx, login_rx) = sync_channel(status_capacity);
    let (actions_tx, actions_rx) =
        sync_channel(presence_capacity.saturating_mul(ACTIONS_PER_PLAYER));
    (
        EdgeLink {
            presence: presence_tx,
            status: status_tx,
            login: login_tx,
            actions: actions_tx,
            status_wait,
        },
        EdgeEvents {
            presence: presence_rx,
            status: status_rx,
            login: login_rx,
            actions: actions_rx,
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

    /// Tells the kernel what a player's client did, in packet order. The edge
    /// never blocks: a full queue drops the action.
    pub fn acted(&self, acted: Acted) {
        if let Err(TrySendError::Full(_)) = self.actions.try_send(acted) {
            tracing::warn!("the client action queue is full; an action was dropped");
        }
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

impl EdgeLink {
    /// Raises the login event and waits for the answer. A full queue, a
    /// kernel that is gone or a wait that ends refuses the login: a login
    /// that no plugin could check does not go through.
    pub async fn login(&self, request: LoginRequest) -> LoginDecision {
        let busy = || LoginDecision::Refuse(Text::plain("The server is busy. Try again."));
        let (reply, answer) = oneshot::channel();
        match self.login.try_send(LoginEvent { request, reply }) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                tracing::warn!("the login queue is full; refusing a login");
                return busy();
            }
            Err(TrySendError::Disconnected(_)) => return busy(),
        }
        // A login waits longer than a status ping: the check may be slow and fails closed.
        let wait = self.status_wait.saturating_add(LOGIN_SLACK);
        match tokio::time::timeout(wait, answer).await {
            Ok(Ok(decision)) => decision,
            Ok(Err(_)) | Err(_) => busy(),
        }
    }
}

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
