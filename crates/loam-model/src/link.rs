//! The bounded channels between the edge and the kernel.
//!
//! The edge never blocks on the kernel: a full queue means the edge answers
//! with its defaults. The kernel drains the queues once for each tick.

use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, TrySendError, sync_channel};
use std::time::Duration;

use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

use crate::login::{LoginDecision, LoginRequest};
use crate::moved::PlayerMoved;
use crate::profile::{ConnectionInfo, PlayerProfile};
use crate::status::{StatusDecision, StatusRequest};
use crate::text::Text;
use crate::world::PlayerCommand;

/// Commands the kernel may queue for one player before it drops the newest.
pub const COMMAND_QUEUE: usize = 256;

/// Queued movements for each place in the presence queue. A client sends
/// about one a tick, so the queue holds a few ticks of a full instance.
const MOVES_PER_PLAYER: usize = 4;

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
    status: SyncSender<StatusEvent>,
    login: SyncSender<LoginEvent>,
    moves: SyncSender<PlayerMoved>,
    status_wait: Duration,
}

/// The kernel's end of the channels.
#[derive(Debug)]
pub struct EdgeEvents {
    presence: Receiver<EdgeEvent>,
    status: Receiver<StatusEvent>,
    login: Receiver<LoginEvent>,
    moves: Receiver<PlayerMoved>,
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
    let (moves_tx, moves_rx) = sync_channel(presence_capacity.saturating_mul(MOVES_PER_PLAYER));
    (
        EdgeLink {
            presence: presence_tx,
            status: status_tx,
            login: login_tx,
            moves: moves_tx,
            status_wait,
        },
        EdgeEvents {
            presence: presence_rx,
            status: status_rx,
            login: login_rx,
            moves: moves_rx,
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

    /// Tells the kernel that a player moved. The edge never blocks: a full
    /// queue drops the movement, and the next packet of the client replaces it.
    pub fn moved(&self, moved: PlayerMoved) {
        if let Err(TrySendError::Full(_)) = self.moves.try_send(moved) {
            tracing::warn!("the movement queue is full; a position was dropped");
        }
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
    pub(crate) fn feed_status(&self, request: StatusRequest) -> crate::recorded::Fed {
        let (reply, answer) = oneshot::channel();
        if self
            .status
            .try_send(StatusEvent { request, reply })
            .is_err()
        {
            tracing::warn!("a replayed status request found the queue full");
        }
        crate::recorded::Fed::Status(answer)
    }

    pub(crate) fn feed_login(&self, request: LoginRequest) -> crate::recorded::Fed {
        let (reply, answer) = oneshot::channel();
        if self.login.try_send(LoginEvent { request, reply }).is_err() {
            tracing::warn!("a replayed login found the queue full");
        }
        crate::recorded::Fed::Login(answer)
    }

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
        match tokio::time::timeout(self.status_wait, answer).await {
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

    /// Every movement queued since the last call, in order.
    #[must_use]
    pub fn drain_moves(&self) -> Vec<PlayerMoved> {
        drain(&self.moves, usize::MAX)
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
