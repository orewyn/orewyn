//! The messages of the link between a game and the service instance, encoded
//! as [`super::super::protocol`] does.

use serde::{Deserialize, Serialize};

use super::Claim;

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
    Claim { id: u64, key: String },
}

/// What the service instance sends.
#[derive(Debug, Serialize, Deserialize)]
pub(in crate::instance::cluster) enum FromService {
    /// The answer to a write, in the order of the writes.
    Written { seq: u64, written: bool },
    /// The answer to a call, as `orewyn_shared::world::cluster` writes it.
    Answered { id: u64, answer: Vec<u8> },
    /// The answer to the claim `id`.
    Claimed { id: u64, claim: Claim },
}
