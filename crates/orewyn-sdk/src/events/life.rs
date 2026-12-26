//! `orewyn:player/death` and `respawn`
//! ([ADR-0436](../../../../docs/adr/ADR-0436-plugins-decide-death-and-respawn.md)).

use alloc::string::String;

use super::decisions::{Cancellable, FieldDef, Kind, Rule, decide_fn};
use super::{Decisions, Event, Raised, Value};
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// `orewyn:player/death`: a player has no health left. A cancel leaves them alive with full
/// health.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerDeath {
    /// The player.
    pub player: PlayerHandle,
    /// The player who dealt the last blow, if one did.
    pub killer: Option<PlayerHandle>,
    /// The damage type, such as `minecraft:fall`.
    pub kind: String,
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
    FieldDef {
        field: "cancel",
        rule: Rule::Veto,
        kinds: &[Kind::Allow, Kind::Cancel],
    },
    FieldDef {
        field: "keep-inventory",
        rule: Rule::Value,
        kinds: &[Kind::Override, Kind::Set],
    },
];

/// The fields of `orewyn:player/respawn`.
pub const RESPAWN_FIELDS: &[FieldDef] = &[
    FieldDef {
        field: "cancel",
        rule: Rule::Veto,
        kinds: &[Kind::Allow, Kind::Cancel],
    },
    FieldDef {
        field: "to",
        rule: Rule::Value,
        kinds: &[Kind::Override, Kind::Set],
    },
];

macro_rules! life_event {
    ($event:ident, $name:literal, $fields:ident) => {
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
            const FIELDS: &'static [FieldDef] = $fields;
        }
    };
}

life_event!(PlayerDeath, "orewyn:player/death", DEATH_FIELDS);
life_event!(PlayerRespawn, "orewyn:player/respawn", RESPAWN_FIELDS);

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
    })
}

pub(super) fn respawn(r: pe::RespawnRequest) -> Raised {
    Raised::PlayerRespawn(PlayerRespawn {
        player: PlayerHandle::from_wit(r.player),
        to: r.to,
    })
}
