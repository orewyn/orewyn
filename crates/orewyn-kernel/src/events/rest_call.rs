//! What the events of sleeping and respawn points carry.

use super::wire::Body;
use orewyn_contracts::contracts::Handle;

/// Why a sleeper gets up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeReason {
    /// The player asked to. Only this can be refused.
    Asked,
    /// The night is over.
    Day,
    /// It was hurt or died.
    Hurt,
    /// It left the bed's place or world.
    Moved,
    /// The bed is gone.
    BedGone,
}

/// What a player is about to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestAct {
    /// Lie down (`orewyn:player/sleep`).
    Sleep,
    /// Get up (`orewyn:player/wake`).
    Wake(WakeReason),
    /// Keep a respawn point (`orewyn:player/respawn-point`).
    RespawnPoint,
}

/// What a sleep, wake or respawn point event carries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RestCall {
    /// Who rests.
    pub player: Handle,
    /// The head of the bed, or the respawn anchor.
    pub block: [i32; 3],
    /// What it does.
    pub act: RestAct,
}

impl Body {
    /// Whether it tells of something that has happened already, which no cancel undoes.
    pub(crate) fn happened(&self) -> bool {
        match self {
            Self::Rest(RestCall {
                act: RestAct::Wake(why),
                ..
            }) => *why != WakeReason::Asked,
            Self::Change(call) => call.change.happened(),
            _ => false,
        }
    }
}
