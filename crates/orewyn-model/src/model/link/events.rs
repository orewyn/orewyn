//! The events on the queues, and the kernel's end of them.

use std::sync::atomic::Ordering;
use std::sync::mpsc::{Receiver, TryRecvError};

use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

use super::EdgeEvents;
use crate::model::action::Acted;
use crate::model::client_info::ClientChange;
use crate::model::command::Suggestions;
use crate::model::login::{LoginDecision, LoginRequest};
use crate::model::profile::{ConnectionInfo, PlayerProfile};
use crate::model::status::{StatusDecision, StatusRequest};
use crate::model::world::PlayerCommand;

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
    /// The `traceparent` of the login, for an instance that the event goes to.
    pub trace: Option<String>,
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
        self.drain_some_presence(usize::MAX)
    }

    /// Up to `max` player events, in order. The rest wait in the queue.
    #[must_use]
    pub fn drain_some_presence(&self, max: usize) -> Vec<EdgeEvent> {
        let events = drain(&self.presence, max);
        let taken = u64::try_from(events.len()).unwrap_or(u64::MAX);
        self.acts.presence.fetch_sub(taken, Ordering::Release);
        self.acts
            .changes
            .give_back(events.iter().filter_map(|event| match event {
                EdgeEvent::Client { uuid, .. } => Some(*uuid),
                _ => None,
            }));
        events
    }

    /// Every client action queued since the last call, in order.
    #[must_use]
    pub fn drain_actions(&self) -> Vec<Acted> {
        let taken = self.drain_some_actions(usize::MAX);
        taken.into_iter().map(|(_, acted)| acted).collect()
    }

    /// Up to `max` client actions, in order, each with the number of player events that
    /// were queued before it. The rest wait, and still count as waiting.
    #[must_use]
    pub fn drain_some_actions(&self, max: usize) -> Vec<(u64, Acted)> {
        // Read before the drain: what arrives during it is fresh again.
        let queued = self.acts.queued.load(Ordering::Acquire);
        let taken = drain(&self.actions, max);
        self.acts
            .shares
            .give_back(taken.iter().map(|(_, a)| a.uuid));
        if taken.len() < max {
            self.acts.seen.store(queued, Ordering::Relaxed);
        }
        taken
    }

    #[cfg(feature = "instance")]
    /// Whether actions wait that no drain has seen: one read of a counter.
    #[must_use]
    pub fn has_actions(&self) -> bool {
        self.acts.queued.load(Ordering::Acquire) != self.acts.seen.load(Ordering::Relaxed)
    }

    #[cfg(feature = "instance")]
    /// Whether player events or replies wait in the queue.
    #[must_use]
    pub fn has_presence(&self) -> bool {
        self.acts.presence.load(Ordering::Acquire) != 0
    }

    #[cfg(feature = "instance")]
    /// Makes each queued action from now on unpark this thread.
    pub fn wake_this_thread(&self) {
        // The kernel has one thread.
        let _ = self.acts.reader.set(std::thread::current());
    }

    /// The connection figures of every player who sent something since the last call.
    #[must_use]
    pub fn take_health(&self) -> Vec<Acted> {
        self.meters.take()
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
    /// A proxy is about to move a player, and asks whether the client may
    /// stay in play.
    Switching {
        /// The move.
        request: crate::model::SwitchRequest,
        /// What the plugins decide. The edge may have stopped waiting.
        answer: oneshot::Sender<crate::model::Transition>,
    },
    /// An accepted login ended before play.
    LoginAbandoned {
        /// Who.
        uuid: Uuid,
    },
    /// A command line from standard input or RCON.
    Console {
        /// The line, with or without its `/`.
        line: String,
        /// Where the kernel sends what the command says, for RCON; `None` for
        /// standard input, which reads the log.
        answer: Option<oneshot::Sender<String>>,
    },
    /// What another game instance or the service instance sent.
    Said(crate::model::ClusterSaid),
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
    /// The recorded answer of a name lookup, in a replay.
    Looked {
        /// Which lookup.
        ticket: u64,
        /// What it found.
        found: crate::model::directory::Lookup,
    },
    /// A thread of a `/place structure` answered, in a replay.
    Placed {
        /// Which placement.
        ticket: u64,
    },
    /// The database answered a plugin.
    Database(Box<crate::model::reply::HostReply>),
    /// A structure search of a plugin ended.
    Located(Box<crate::model::reply::HostReply>),
    /// A search of a plugin for the nearest biome or point of interest ended.
    Nearest(Box<crate::model::reply::HostReply>),
    /// The biomes that a generator puts at positions.
    Biomes(Box<crate::model::reply::HostReply>),
    /// A picture of a plugin was drawn.
    Rendered(Box<crate::model::reply::HostReply>),
    /// A job of a plugin ended.
    Computed(Box<crate::model::reply::HostReply>),
    /// The answer of a cluster call.
    Cluster(Box<crate::model::reply::HostReply>),
    /// The profile service answered a plugin.
    Profiled(Box<crate::model::reply::HostReply>),
    /// A call on the data of a player who is away is done.
    AwayData(Box<crate::model::reply::HostReply>),
    /// The folder of a plugin changed on disk.
    Folder(Box<crate::model::FolderChange>),
    /// An HTTP request of a plugin was answered.
    Fetched(Box<crate::model::reply::HostReply>),
    /// An HTTP request for a plugin.
    Http(Box<crate::model::http::HttpCall>),
}
