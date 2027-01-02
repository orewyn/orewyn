//! When a spectator starts and stops viewing through something.

use crate::Uuid;
use crate::events::Raised;
use crate::events::decl::event;
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// Why a view ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SpectateEndReason {
    /// The spectator sneaked.
    Sneak,
    /// The spectator was teleported, or moved to another world.
    Teleport,
    /// The spectator left spectator mode.
    GameMode,
    /// The target left the world of the spectator, or is hidden from it now.
    TargetLeft,
    /// A command or a plugin gave the spectator its own view back.
    Stopped,
    /// The spectator views through another target now. A `PlayerSpectateStart` follows.
    Switched,
}

/// `orewyn:player/spectate-start`: a spectator began to view through a player, an entity or an
/// NPC, by a click, by `/spectate` or by `ctx.spectate`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerSpectateStart {
    /// The spectator.
    pub player: PlayerHandle,
    /// What it views through.
    pub target: Uuid,
}

/// `orewyn:player/spectate-end`: a view ended. A player that leaves the instance raises only
/// `orewyn:player/leave`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PlayerSpectateEnd {
    /// The spectator.
    pub player: PlayerHandle,
    /// What it viewed through.
    pub target: Uuid,
    /// Why.
    pub reason: SpectateEndReason,
}

event! {
    PlayerSpectateStart => "orewyn:player/spectate-start";
    PlayerSpectateEnd => "orewyn:player/spectate-end";
}

pub(super) fn start(player: PlayerHandle, target: &str) -> Raised {
    Raised::PlayerSpectateStart(PlayerSpectateStart {
        player,
        target: Uuid::sent(target),
    })
}

pub(super) fn end(player: PlayerHandle, end: &pe::SpectateEnd) -> Raised {
    Raised::PlayerSpectateEnd(PlayerSpectateEnd {
        player,
        target: Uuid::sent(&end.target),
        reason: match end.reason {
            pe::SpectateEndReason::Sneak => SpectateEndReason::Sneak,
            pe::SpectateEndReason::Teleport => SpectateEndReason::Teleport,
            pe::SpectateEndReason::GameMode => SpectateEndReason::GameMode,
            pe::SpectateEndReason::TargetLeft => SpectateEndReason::TargetLeft,
            pe::SpectateEndReason::Stopped => SpectateEndReason::Stopped,
            pe::SpectateEndReason::Switched => SpectateEndReason::Switched,
        },
    })
}
