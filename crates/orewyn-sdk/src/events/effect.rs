//! `orewyn:player/effect-change`: a player is about to get or lose a status effect
//! ([ADR-0437](../../../../docs/adr/ADR-0437-effect-changes-wait-for-plugins.md)).

use alloc::string::String;

use super::decisions::{Cancellable, FieldDef, Kind, Modifier, Rule, decide_fn};
use super::{Decisions, Event, Raised, Value};
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

pub use pe::EffectAction;

/// `orewyn:player/effect-change`: a player is about to get or lose a status effect. A cancel
/// keeps the effects as they are. An effect that runs out, and those that a death ends,
/// raise none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayerEffectChange {
    /// Whose effects change.
    pub player: PlayerHandle,
    /// The effect's name, such as `speed`.
    pub effect: String,
    /// Whether the player gets or loses it.
    pub action: EffectAction,
    /// The level minus one.
    pub amplifier: u8,
    /// Ticks, or -1 for one that never ends.
    pub duration: i32,
    /// Whether it shows particles.
    pub particles: bool,
}

const NUMBER: &[Kind] = &[Kind::Override, Kind::Set, Kind::Modify];

/// The fields of `orewyn:player/effect-change`.
pub const EFFECT_FIELDS: &[FieldDef] = &[
    FieldDef {
        field: "cancel",
        rule: Rule::Veto,
        kinds: &[Kind::Allow, Kind::Cancel],
    },
    FieldDef {
        field: "amplifier",
        rule: Rule::Value,
        kinds: NUMBER,
    },
    FieldDef {
        field: "duration",
        rule: Rule::Value,
        kinds: NUMBER,
    },
];

impl Event for PlayerEffectChange {
    const NAME: &'static str = "orewyn:player/effect-change";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::PlayerEffectChange(e) => Some(e),
            _ => None,
        }
    }
}

impl Cancellable for PlayerEffectChange {
    const FIELDS: &'static [FieldDef] = EFFECT_FIELDS;
}

impl Decisions<PlayerEffectChange> {
    decide_fn!(
        /// Sets the level minus one. A removal ignores it.
        set_amplifier, EFFECT_FIELDS, "amplifier",
        value Set(u8) => |v| Value::Int(i64::from(v)));
    decide_fn!(
        /// Sets the ticks, or -1 for an effect that never ends. A removal ignores it.
        set_duration, EFFECT_FIELDS, "duration",
        value Set(i32) => |v| Value::Int(i64::from(if v < 0 { i32::MAX } else { v })));

    /// Changes the level minus one.
    #[must_use]
    pub fn modify_amplifier(self, modifier: Modifier) -> Self {
        self.add_op(EFFECT_FIELDS, "amplifier", super::Op::Modify(modifier))
    }

    /// Changes the ticks. An effect that never ends counts as `i32::MAX` of them, so it
    /// stays practically endless.
    #[must_use]
    pub fn modify_duration(self, modifier: Modifier) -> Self {
        self.add_op(EFFECT_FIELDS, "duration", super::Op::Modify(modifier))
    }
}

pub(super) fn change(r: pe::EffectRequest) -> Raised {
    Raised::PlayerEffectChange(PlayerEffectChange {
        player: PlayerHandle::from_wit(r.player),
        effect: r.effect,
        action: r.action,
        amplifier: r.amplifier,
        duration: r.duration,
        particles: r.particles,
    })
}
