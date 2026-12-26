//! The messages of the link between a game and the service instance, encoded
//! as [`super::super::protocol`] does.

use serde::{Deserialize, Serialize};

use super::Claim;
use crate::model::{Text, Whisper};

/// What a game instance sends.
#[derive(Debug, Serialize, Deserialize)]
pub(in crate::instance::cluster) enum ToService {
    /// A write of the outbox, as [`super::WriteId`] and
    /// [`super::ServiceStorage::put`] take it. With an empty value it is a
    /// release, as [`super::ServiceStorage::release`] takes it.
    Write {
        stream: String,
        seq: u64,
        oldest: u64,
        key: String,
        epoch: u64,
        value: Vec<u8>,
    },
    /// A call of a cluster-scope contract; `id` names its answer.
    Call {
        id: u64,
        contract: String,
        function: String,
        args: Vec<u8>,
    },
    /// A claim of a key, as [`super::ServiceStorage::claim`] takes it.
    Claim {
        id: u64,
        key: String,
        /// A player waits to join with it, so whoever holds it is to give it
        /// up.
        #[serde(default)]
        join: bool,
        /// The `traceparent` of the player's login, if it is exported.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        trace: Option<String>,
    },
    /// A request for every shared entry, and for each one that is written from
    /// then on.
    SendShared,
    /// A chat line for the players of every other game instance. It is not
    /// kept: an instance that is not linked misses it.
    Chat { line: Text },
    /// A private message for a player of another game instance.
    Whisper(Whisper),
    /// The names of the players online here, all of them each time.
    Online { names: Vec<String> },
}

/// What the service instance sends.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(in crate::instance::cluster) enum FromService {
    /// The answer to a write, in the order of the writes.
    Written { seq: u64, written: bool },
    /// The answer to a call, as `orewyn_shared::world::cluster` writes it.
    Answered { id: u64, answer: Vec<u8> },
    /// The answer to the claim `id`.
    Claimed { id: u64, claim: Claim },
    /// A shared entry of the access lists, as it is now.
    Shared { key: String, value: Vec<u8> },
    /// Every entry that the service has has been sent, after [`ToService::SendShared`].
    AllShared,
    /// A player waits to join elsewhere with a key that this instance holds.
    Wanted { key: String },
    /// A chat line that another game instance showed.
    Chat { line: Text },
    /// A private message for a player of this instance.
    Whisper(Whisper),
    /// Whether another game instance has the player of a
    /// [`ToService::Whisper`].
    Whispered { whisper: Whisper, found: bool },
}
