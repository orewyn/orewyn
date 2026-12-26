//! Who a name belongs to, asked outside the tick
//! ([ADR-0329](../../docs/adr/ADR-0329-offline-players-by-name.md)).

use std::fmt::Debug;
use std::sync::mpsc::Receiver;

use serde::{Deserialize, Serialize};

use crate::model::ManagedPlayer;
use crate::model::link::{EdgeEvent, EdgeLink};
use orewyn_shared::world::fetch::{Outcome, Outgoing};
use orewyn_shared::world::profiles::Answer;
use uuid::Uuid;

/// What the lookup of a name found.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Lookup {
    /// The player, with the name as their profile writes it.
    Found(ManagedPlayer),
    /// No player has the name.
    Unknown,
    /// The profile service did not answer.
    Unavailable,
}

/// The players whom an instance in online mode can name while they are away.
pub trait Directory: Debug + Send + Sync {
    /// Asks who has `name`, without waiting. `None` when the answer comes as
    /// a recorded input, in a replay.
    fn find(&self, name: &str) -> Option<Receiver<Lookup>>;

    /// Remembers a player who joined.
    fn seen(&self, player: ManagedPlayer);
}

/// Whose profile a plugin asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Who {
    /// By a name that passes [`valid_name`].
    Name(String),
    /// By UUID.
    Id(Uuid),
}

/// Where plugins get profiles from, online players or not.
pub trait ProfileSource: Debug + Send + Sync {
    /// Asks for a profile without waiting. `done` gets the answer later, never
    /// on the caller's thread, and may block.
    fn profile(&self, who: Who, done: Box<dyn FnOnce(Answer) + Send>);
}

/// Whether Mojang gives out such a name: 1 to 16 ASCII letters, digits or `_`.
#[must_use]
pub fn valid_name(name: &str) -> bool {
    (1..=16).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

impl EdgeLink {
    /// Tells the kernel that a placement of the recording had its answer, in a replay.
    pub(crate) fn placed(&self, ticket: u64) {
        if self
            .presence
            .try_send(EdgeEvent::Placed { ticket })
            .is_err()
        {
            tracing::warn!("a replayed placement found the queue full");
        }
    }

    /// Gives the kernel the recorded answer of a lookup, in a replay.
    pub(crate) fn looked(&self, ticket: u64, found: Lookup) {
        let answer = EdgeEvent::Looked { ticket, found };
        if self.presence.try_send(answer).is_err() {
            tracing::warn!("a replayed name lookup found the queue full");
        }
    }
}

/// Who sends the requests of plugins.
pub trait Fetcher: Send + Sync {
    /// Sends the request of the plugin `plugin`, beside the tick, and gives `done` what
    /// came of it. `done` is called once.
    fn fetch(&self, plugin: &str, request: Outgoing, done: Box<dyn FnOnce(Outcome) + Send>);
}
