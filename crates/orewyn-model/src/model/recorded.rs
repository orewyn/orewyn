//! What the kernel drains from the edge, in a form a replay can feed back
//! ([ADR-0052](../../docs/adr/ADR-0052-the-replay-boundary-at-the-kernels-input.md)).

use crate::model::link::EdgeEvent;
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

mod chunks;
mod flat;

pub use chunks::ChunkJobs;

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
    /// What a world took in of its chunk steps and reads between two ticks
    /// ([ADR-2777](../../../../docs/adr/ADR-2777-chunk-steps-are-taken-in-between-ticks.md)).
    ChunkSteps {
        /// Which world.
        world: String,
        /// What it did.
        jobs: Box<ChunkJobs>,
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
    /// A move of a proxy's player waited for decisions.
    Switching(crate::model::SwitchRequest),
    /// The database answered a plugin; a replay needs no database.
    Database(Box<HostReply>),
    /// A structure search of a plugin ended; a replay searches nothing.
    Located(Box<HostReply>),
    /// A search of a plugin for the nearest biome or point ended; a replay searches nothing.
    Nearest(Box<HostReply>),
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
    /// The biomes that a generator puts at positions.
    Biomes(Box<HostReply>),
    /// A call on the data of a player who is away ended; a replay changes nothing.
    AwayData(Box<HostReply>),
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
            } => {
                return Fed::Commands(self.join_holding(
                    Semaphore::MAX_PERMITS,
                    profile,
                    connection,
                    saved.map(|s| *s),
                ));
            }
            Input::Login(request) => return self.feed_login(request),
            Input::Status(request) => return self.feed_status(request),
            // Nobody waits for the answer of a replay.
            Input::Switching(request) => {
                let (answer, _) = oneshot::channel();
                self.presence_event(EdgeEvent::Switching { request, answer });
            }
            Input::Left { uuid } => self.left(uuid),
            Input::LoginAbandoned { uuid } => self.login_abandoned(uuid),
            Input::Client { uuid, change } => self.queue_change(uuid, change),
            Input::Console(line) => self.console(line),
            // Nobody waits for the answer of a replay.
            Input::Rcon(line) => drop(self.rcon(line)),
            Input::Looked { ticket, found } => self.looked(ticket, found),
            Input::Placed { ticket } => self.placed(ticket),
            // Whoever replays feeds what `Input::flat` gives; the kernel of a replay
            // takes the actions at the point they name.
            Input::Taken { .. } | Input::ChunkSteps { .. } => {}
            Input::Acted(acted) => self.queue_action(acted),
            Input::Database(reply) => answered(&self.database(reply), "database reply"),
            Input::Located(reply) => answered(&self.located(reply), "structure search"),
            Input::Nearest(reply) => answered(&self.nearest(reply), "nearest search"),
            Input::Biomes(reply) => answered(&self.biomes(reply), "biomes of a generator"),
            Input::Folder(change) => {
                if !self.folder(*change) {
                    tracing::warn!("a replayed folder change found the queue full");
                }
            }
            Input::AwayData(reply) => answered(&self.away_data(reply), "player data"),
            Input::Profiled(reply) => answered(&self.profiled(reply), "profile"),
            Input::Fetched(reply) => answered(&self.fetched(reply), "HTTP answer"),
            Input::Rendered(reply) => answered(&self.rendered(reply), "picture"),
            Input::Computed(reply) => answered(&self.computed(reply), "job result"),
            Input::Said(said) => self.cluster(said),
            Input::Cluster(reply) => answered(&self.called(reply), "cluster answer"),
            // Nobody waits for the reply of a replay.
            Input::Management(call) => drop(self.manage(call)),
            // Nobody waits for the response of a replay.
            Input::Http(request) => {
                if self.http(*request).is_none() {
                    tracing::warn!("a replayed HTTP request found the queue full");
                }
            }
        }
        Fed::Nothing
    }
}

/// Says when the queue had no room for a replayed answer.
fn answered(sent: &Result<(), Box<HostReply>>, what: &str) {
    if sent.is_err() {
        tracing::warn!("a replayed {what} found the queue full");
    }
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
