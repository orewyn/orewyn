//! `orewyn:player/death` and `respawn`
//! ([ADR-0436](../../../../docs/adr/ADR-0436-plugins-decide-death-and-respawn.md)).

use super::decl::{CANCEL, TEXT, event, value};
use alloc::string::String;

use super::decisions::{FieldDef, decide_fn};
use super::drops::Savable;
use super::{Decisions, Raised, Value};
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// `orewyn:player/death`: a player has no health left. A cancel leaves them alive, with
/// full health unless [`set_health`](Decisions::set_health) says otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerDeath {
    /// The player.
    pub player: PlayerHandle,
    /// The player who dealt the last blow, if one did.
    pub killer: Option<PlayerHandle>,
    /// The damage type, such as `minecraft:fall`.
    pub kind: String,
    /// Whether the damage bypasses invulnerability, such as the void.
    pub bypasses_invulnerability: bool,
    /// The item ID in the main hand.
    pub main_hand: Option<String>,
    /// The item ID in the off hand.
    pub off_hand: Option<String>,
}

/// `orewyn:player/respawn`: a dead player asked to come back. A cancel leaves them on the
/// death screen, where they can ask again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerRespawn {
    /// The player.
    pub player: PlayerHandle,
    /// The ID of the world that they come back in unless a plugin sets another.
    pub to: String,
}

/// The fields of `orewyn:player/death`.
pub const DEATH_FIELDS: &[FieldDef] = &[
    CANCEL,
    value("health", TEXT),
    value("totem", TEXT),
    value("keep-inventory", TEXT),
];

/// The fields of `orewyn:player/respawn`.
pub const RESPAWN_FIELDS: &[FieldDef] = &[CANCEL, value("to", TEXT)];

event! {
    PlayerDeath => "orewyn:player/death", DEATH_FIELDS;
    PlayerRespawn => "orewyn:player/respawn", RESPAWN_FIELDS;
}

impl Decisions<PlayerDeath> {
    decide_fn!(
        /// Sets whether the player keeps what they carry and their experience. Without a
        /// decision the world's `keep_inventory` game rule holds.
        set_keep_inventory, DEATH_FIELDS, "keep-inventory",
        value Set(bool) => |keep| Value::Int(i64::from(keep)));
    decide_fn!(
        /// The same at override rank.
        override_keep_inventory, DEATH_FIELDS, "keep-inventory",
        value Override(bool) => |keep| Value::Int(i64::from(keep)));
}

impl Savable for PlayerDeath {}

impl Decisions<PlayerRespawn> {
    decide_fn!(
        /// Brings the player back at the spawn point of another world, by its ID. If no
        /// such world has chunks and no other decision names one that has, the respawn is
        /// refused.
        set_respawn_world, RESPAWN_FIELDS, "to", into Set(impl Into<String>) => Value::Str);
    decide_fn!(
        /// Sets the target world at override rank.
        override_respawn_world, RESPAWN_FIELDS, "to", into Override(impl Into<String>) => Value::Str);
}

pub(super) fn death(r: pe::DeathRequest) -> Raised {
    Raised::PlayerDeath(PlayerDeath {
        player: PlayerHandle::from_wit(r.player),
        killer: r.killer.map(PlayerHandle::from_wit),
        kind: r.kind,
        bypasses_invulnerability: r.bypasses_invulnerability,
        main_hand: r.main_hand,
        off_hand: r.off_hand,
    })
}

pub(super) fn respawn(r: pe::RespawnRequest) -> Raised {
    Raised::PlayerRespawn(PlayerRespawn {
        player: PlayerHandle::from_wit(r.player),
        to: r.to,
    })
}
