//! The bounded channels between the edge and the kernel.
//!
//! The edge never blocks on the kernel: a full queue means the edge answers
//! with its defaults. The kernel drains the queues once for each tick.

mod console;
mod cookies;
mod events;

pub use events::{LoginEvent, StatusEvent};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, TrySendError, sync_channel};
use std::time::Duration;

use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

use crate::model::action::Acted;
use crate::model::client_info::ClientChange;
use crate::model::command::Suggestions;
use crate::model::login::{LoginDecision, LoginRequest};
use crate::model::profile::{ConnectionInfo, PlayerProfile};
use crate::model::status::{StatusDecision, StatusRequest};
use crate::model::text::Text;
use crate::model::world::PlayerCommand;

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
        /// What a replay knows of them; the edge gives `None` and the
        /// kernel reads its player store.
        saved: Option<Box<crate::model::player_data::SavedPlayer>>,
        /// Where the kernel sends what the player's client must show.
        commands: mpsc::Sender<PlayerCommand>,
    },
    /// A player left.
    Left {
        /// Who.
        uuid: Uuid,
    },
    /// A command line from standard input or a remote console.
    Console {
        /// The line, with or without its `/`.
        line: String,
        /// Where the kernel sends what the command says; `None` for standard
        /// input, which reads the log.
        answer: Option<oneshot::Sender<String>>,
    },
    /// A call of a management client.
    Manage {
        /// What it asks.
        call: crate::model::management::ManagementCall,
        /// Where the kernel sends the result.
        answer: oneshot::Sender<crate::model::management::ManagementReply>,
    },
    /// The console asks what may complete its line. Not an input of a tick:
    /// it changes nothing, so a replay does not hold it.
    Complete {
        /// The line up to the cursor, with or without its `/`.
        line: String,
        /// Where the kernel sends the completions.
        answer: oneshot::Sender<Suggestions>,
    },
    /// A player's client changed in play.
    Client {
        /// Who.
        uuid: Uuid,
        /// What changed.
        change: ClientChange,
    },
    /// The database answered a plugin.
    Database(Box<crate::model::reply::HostReply>),
    /// A structure search of a plugin ended.
    Located(Box<crate::model::reply::HostReply>),
    /// A picture of a plugin was drawn.
    Rendered(Box<crate::model::reply::HostReply>),
    /// An HTTP request for a plugin.
    Http(Box<crate::model::http::HttpCall>),
}

/// The least time a login waits for the kernel.
const LOGIN_WAIT: Duration = Duration::from_secs(5);

/// The edge's end of the channels.
#[derive(Debug, Clone)]
pub struct EdgeLink {
    pub(crate) presence: SyncSender<EdgeEvent>,
    pub(crate) status: SyncSender<StatusEvent>,
    pub(crate) login: SyncSender<LoginEvent>,
    actions: SyncSender<Acted>,
    status_wait: Duration,
    cookies: cookies::Wanted,
}

/// The kernel's end of the channels.
#[derive(Debug)]
pub struct EdgeEvents {
    presence: Receiver<EdgeEvent>,
    status: Receiver<StatusEvent>,
    login: Receiver<LoginEvent>,
    actions: Receiver<Acted>,
    cookies: cookies::Wanted,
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
    let cookies = cookies::Wanted::default();
    (
        EdgeLink {
            presence: presence_tx,
            status: status_tx,
            login: login_tx,
            actions: actions_tx,
            status_wait,
            cookies: Arc::clone(&cookies),
        },
        EdgeEvents {
            presence: presence_rx,
            status: status_rx,
            login: login_rx,
            actions: actions_rx,
            cookies,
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
        // A login waits longer than a status ping: it fails closed, so a tick that is late must
        // not refuse the player.
        let wait = self.status_wait.saturating_add(LOGIN_SLACK).max(LOGIN_WAIT);
        match tokio::time::timeout(wait, answer).await {
            Ok(Ok(decision)) => decision,
            Ok(Err(_)) | Err(_) => busy(),
        }
    }
}
