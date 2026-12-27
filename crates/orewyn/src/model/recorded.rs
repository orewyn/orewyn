//! What the kernel drains from the edge, in a form a replay can feed back
//! ([ADR-0052](../../docs/adr/ADR-0052-the-replay-boundary-at-the-kernels-input.md)).

use serde::{Deserialize, Serialize};
use tokio::sync::{Semaphore, mpsc, oneshot};
use uuid::Uuid;

use crate::model::action::Acted;
use crate::model::client_info::ClientChange;
use crate::model::link::{EdgeLink, LoginEvent, StatusEvent};
use crate::model::login::{LoginDecision, LoginRequest};
use crate::model::profile::{ConnectionInfo, PlayerProfile};
use crate::model::reply::HostReply;
use crate::model::status::{StatusDecision, StatusRequest};
use crate::model::world::PlayerCommand;

mod flat;

/// One input that the kernel took from the edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case", rename_all_fields = "kebab-case")]
pub enum Input {
    /// What was taken in between two ticks, at `point` 0, or between two steps of a tick:
    /// client actions and player events, in the order they were applied.
    Taken {
        /// The place in the tick.
        point: u32,
        /// The inputs, in order.
        inputs: Vec<Input>,
    },
    /// A player entered play.
    Joined {
        /// Who.
        profile: PlayerProfile,
        /// How they connected.
        connection: ConnectionInfo,
        /// What the player store had of them, so a replay needs no store.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        saved: Option<Box<crate::model::player_data::SavedPlayer>>,
    },
    /// A player left.
    Left {
        /// Who.
        uuid: Uuid,
    },
    /// An accepted login ended before play.
    LoginAbandoned {
        /// Who.
        uuid: Uuid,
    },
    /// The folder of a plugin changed on disk.
    Folder(Box<crate::model::FolderChange>),
    /// A player's client changed.
    Client {
        /// Who.
        uuid: Uuid,
        /// What changed.
        change: ClientChange,
    },
    /// A command line from standard input.
    Console(String),
    /// A command line from RCON.
    Rcon(String),
    /// A name was looked up; a replay asks nobody.
    Looked {
        /// Which lookup, counted from the start of the instance.
        ticket: u64,
        /// What it found.
        found: crate::model::directory::Lookup,
    },
    /// The thread of a `/place structure` answered; a replay waits for its own.
    Placed {
        /// Which placement, counted from the start of the instance.
        ticket: u64,
    },
    /// Something a client did: a movement, a pong.
    Acted(Acted),
    /// A login waited for decisions.
    Login(LoginRequest),
    /// A status request waited for decisions.
    Status(StatusRequest),
    /// The database answered a plugin; a replay needs no database.
    Database(Box<HostReply>),
    /// A structure search of a plugin ended; a replay searches nothing.
    Located(Box<HostReply>),
    /// A picture of a plugin was drawn; a replay draws nothing.
    Rendered(Box<HostReply>),
    /// A job of a plugin ended.
    Computed(Box<HostReply>),
    /// A profile lookup of a plugin ended; a replay asks nobody.
    Profiled(Box<HostReply>),
    /// An HTTP request of a plugin was answered; a replay sends nothing.
    Fetched(Box<HostReply>),
    /// A cluster call of a plugin was answered; a replay calls nothing.
    Cluster(Box<HostReply>),
    /// An HTTP request that reached a plugin, its secret headers redacted.
    Http(Box<orewyn_shared::world::http::Request>),
    /// What the cluster said; a replay links to none.
    Said(crate::model::ClusterSaid),
    /// A call of a management client.
    Management(crate::model::management::ManagementCall),
}

/// What the edge side keeps after it fed one [`Input`]: the places where the
/// kernel's answers arrive.
#[derive(Debug)]
pub enum Fed {
    /// The commands of a player who joined.
    Commands(mpsc::Receiver<PlayerCommand>),
    /// The answer to a status request.
    Status(oneshot::Receiver<StatusDecision>),
    /// The answer to a login.
    Login(oneshot::Receiver<LoginDecision>),
    /// Nothing comes back.
    Nothing,
}

impl EdgeLink {
    fn feed_folder(&self, change: crate::model::FolderChange) -> Fed {
        if !self.folder(change) {
            tracing::warn!("a replayed folder change found the queue full");
        }
        Fed::Nothing
    }

    /// Feeds a recorded input to the kernel, as the edge did when it was
    /// recorded, and returns where the answer arrives. A replay uses this
    /// instead of a connection.
    ///
    /// The command queue of a player who joins here never fills, because no client sets the
    /// pace of a replay. A command that found it full would change the ticks that follow.
    /// The caller empties it.
    #[must_use]
    pub fn feed(&self, input: Input) -> Fed {
        match input {
            Input::Joined {
                profile,
                connection,
                saved,
            } => Fed::Commands(self.join_holding(
                Semaphore::MAX_PERMITS,
                profile,
                connection,
                saved.map(|s| *s),
            )),
            Input::Left { uuid } => {
                self.left(uuid);
                Fed::Nothing
            }
            Input::LoginAbandoned { uuid } => {
                self.login_abandoned(uuid);
                Fed::Nothing
            }
            Input::Client { uuid, change } => {
                self.queue_change(uuid, change);
                Fed::Nothing
            }
            Input::Console(line) => {
                self.console(line);
                Fed::Nothing
            }
            Input::Rcon(line) => {
                // Nobody waits for the answer of a replay.
                drop(self.rcon(line));
                Fed::Nothing
            }
            Input::Looked { ticket, found } => {
                self.looked(ticket, found);
                Fed::Nothing
            }
            Input::Placed { ticket } => {
                self.placed(ticket);
                Fed::Nothing
            }
            // Whoever replays feeds what `Input::flat` gives; the kernel of a replay
            // takes the actions at the point they name.
            Input::Taken { .. } => Fed::Nothing,
            Input::Acted(acted) => {
                self.queue_action(acted);
                Fed::Nothing
            }
            Input::Login(request) => self.feed_login(request),
            Input::Status(request) => self.feed_status(request),
            Input::Database(reply) => answered(&self.database(reply), "database reply"),
            Input::Located(reply) => answered(&self.located(reply), "structure search"),
            Input::Folder(change) => self.feed_folder(*change),
            Input::Profiled(reply) => answered(&self.profiled(reply), "profile"),
            Input::Fetched(reply) => answered(&self.fetched(reply), "HTTP answer"),
            Input::Rendered(reply) => answered(&self.rendered(reply), "picture"),
            Input::Computed(reply) => answered(&self.computed(reply), "job result"),
            Input::Said(said) => {
                self.cluster(said);
                Fed::Nothing
            }
            Input::Cluster(reply) => answered(&self.called(reply), "cluster answer"),
            Input::Management(call) => {
                // Nobody waits for the reply of a replay.
                drop(self.manage(call));
                Fed::Nothing
            }
            Input::Http(request) => {
                // Nobody waits for the response of a replay.
                if self.http(*request).is_none() {
                    tracing::warn!("a replayed HTTP request found the queue full");
                }
                Fed::Nothing
            }
        }
    }
}

/// Says when the queue had no room for a replayed answer.
fn answered(sent: &Result<(), Box<HostReply>>, what: &str) -> Fed {
    if sent.is_err() {
        tracing::warn!("a replayed {what} found the queue full");
    }
    Fed::Nothing
}

impl EdgeLink {
    pub(crate) fn feed_status(&self, request: StatusRequest) -> Fed {
        let (reply, answer) = oneshot::channel();
        if self
            .status
            .try_send(StatusEvent { request, reply })
            .is_err()
        {
            tracing::warn!("a replayed status request found the queue full");
        }
        Fed::Status(answer)
    }

    pub(crate) fn feed_login(&self, request: LoginRequest) -> Fed {
        let (reply, answer) = oneshot::channel();
        if self
            .login
            .try_send(LoginEvent {
                request,
                reply,
                trace: None,
            })
            .is_err()
        {
            tracing::warn!("a replayed login found the queue full");
        }
        Fed::Login(answer)
    }
}
