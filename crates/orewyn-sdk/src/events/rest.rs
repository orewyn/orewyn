//! `orewyn:player/sleep`, `wake` and `respawn-point`
//! ([ADR-0419](../../../../docs/adr/ADR-0419-plugins-decide-sleep.md)).

use super::decisions::{Cancellable, FieldDef, Kind, Rule};
use super::{Event, Raised};
use crate::BlockPos;
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// Why a sleeper gets up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WakeReason {
    /// The player asked to. Only this can be cancelled.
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

/// `orewyn:player/sleep`: a player is about to lie down. A cancel keeps them standing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerSleep {
    /// The player.
    pub player: PlayerHandle,
    /// The head of the bed.
    pub bed: BlockPos,
}

/// `orewyn:player/wake`: a player gets up. A cancel holds only for [`WakeReason::Asked`]. For every
/// other reason the player is up already.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerWake {
    /// The player.
    pub player: PlayerHandle,
    /// The head of the bed.
    pub bed: BlockPos,
    /// Why.
    pub reason: WakeReason,
}

/// `orewyn:player/respawn-point`: a player is about to get another respawn point at a bed or a
/// respawn anchor. A cancel keeps the old one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerRespawnPoint {
    /// The player.
    pub player: PlayerHandle,
    /// The bed's head or the anchor.
    pub block: BlockPos,
}

/// The fields of the three events: each has only `cancel`.
pub const REST_FIELDS: &[FieldDef] = &[FieldDef {
    field: "cancel",
    rule: Rule::Veto,
    kinds: &[Kind::Allow, Kind::Cancel],
}];

macro_rules! rest_event {
    ($event:ident, $name:literal) => {
        impl Event for $event {
            const NAME: &'static str = $name;

            fn from_raised(raised: &Raised) -> Option<&Self> {
                match raised {
                    Raised::$event(e) => Some(e),
                    _ => None,
                }
            }
        }

        impl Cancellable for $event {
            const FIELDS: &'static [FieldDef] = REST_FIELDS;
        }
    };
}

rest_event!(PlayerSleep, "orewyn:player/sleep");
rest_event!(PlayerWake, "orewyn:player/wake");
rest_event!(PlayerRespawnPoint, "orewyn:player/respawn-point");

pub(super) fn sleep(r: pe::SleepRequest) -> Raised {
    Raised::PlayerSleep(PlayerSleep {
        player: PlayerHandle::from_wit(r.player),
        bed: [r.bed.x, r.bed.y, r.bed.z].into(),
    })
}

pub(super) fn wake(r: pe::WakeRequest) -> Raised {
    Raised::PlayerWake(PlayerWake {
        player: PlayerHandle::from_wit(r.player),
        bed: [r.bed.x, r.bed.y, r.bed.z].into(),
        reason: match r.reason {
            pe::WakeReason::Asked => WakeReason::Asked,
            pe::WakeReason::Day => WakeReason::Day,
            pe::WakeReason::Hurt => WakeReason::Hurt,
            pe::WakeReason::Moved => WakeReason::Moved,
            pe::WakeReason::BedGone => WakeReason::BedGone,
        },
    })
}

pub(super) fn respawn_point(r: pe::RespawnPointRequest) -> Raised {
    Raised::PlayerRespawnPoint(PlayerRespawnPoint {
        player: PlayerHandle::from_wit(r.player),
        block: [r.block.x, r.block.y, r.block.z].into(),
    })
}
