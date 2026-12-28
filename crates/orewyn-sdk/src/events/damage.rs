//! `orewyn:player/damage`: a player that is about to be hurt
//! ([ADR-0266](../../../../docs/adr/ADR-0266-melee-damage-is-a-kernel-pipeline-with-stage-events.md)).

use super::decl::{CANCEL, NUMBER, event, value};
use alloc::string::String;

use super::hit::target_entity;
use super::{EntityDamage, TargetEntity};
use super::decisions::{FieldDef, Hit, Modifier, decide_fn};
use super::{Decisions, Raised, Value};
use crate::handles::PlayerHandle;
use crate::world::orewyn::player::events as pe;

/// `orewyn:player/damage`: a player is about to be hurt. The amounts are the inputs of the
/// reduction stages, in the order they run. A cancel keeps the player unhurt.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerDamage {
    /// Who is hurt.
    pub player: PlayerHandle,
    /// The player who did it, if one did.
    pub attacker: Option<PlayerHandle>,
    /// The mob that did it, if no player did: it bit, hit or shot the player. Its `uuid` is
    /// the ID that the mind of a mob knows it by.
    pub attacker_mob: Option<TargetEntity>,
    /// The damage type, such as `minecraft:player_attack`.
    pub kind: String,
    /// Damage that enters the armour stage.
    pub damage: f32,
    /// Armour points.
    pub armor: f32,
    /// Armour toughness.
    pub toughness: f32,
    /// Added to the armour fraction by the weapon.
    pub armor_effectiveness: f32,
    /// The resistance level. 0 is none and 5 stops all damage.
    pub resistance: u32,
    /// Enchantment protection points.
    pub protection: f32,
    /// The absorption hit points that the damage can use.
    pub absorption: f32,
}

/// The fields of `orewyn:player/damage`.
pub const DAMAGE_FIELDS: &[FieldDef] = &[
    CANCEL,
    value("damage", NUMBER),
    value("armor", NUMBER),
    value("toughness", NUMBER),
    value("armor-effectiveness", NUMBER),
    value("resistance", NUMBER),
    value("protection", NUMBER),
    value("absorption", NUMBER),
];

event! {
    PlayerDamage => "orewyn:player/damage", DAMAGE_FIELDS;
}

/// The event carries thousandths.
#[expect(clippy::cast_possible_truncation, reason = "bounded game numbers")]
fn milli(value: f32) -> Value {
    Value::Int((f64::from(value) * 1000.0) as i64)
}

fn scaled(modifier: Modifier) -> Modifier {
    match modifier {
        Modifier::Plus(x) => Modifier::Plus(x * 1000.0),
        Modifier::Times(x) => Modifier::Times(x),
        Modifier::Clamp { low, high } => Modifier::Clamp {
            low: low * 1000.0,
            high: high * 1000.0,
        },
    }
}

macro_rules! stage {
    ($field:literal, $set:ident, $over:ident, $modify:ident) => {
        impl<E: Hit> Decisions<E> {
            decide_fn!(
                /// Sets this input of the stages.
                $set, DAMAGE_FIELDS, $field, value Set(f32) => milli);
            decide_fn!(
                /// Sets this input of the stages at override rank.
                $over, DAMAGE_FIELDS, $field, value Override(f32) => milli);

            /// Changes this input of the stages, in hit points or armour points.
            #[must_use]
            pub fn $modify(self, modifier: Modifier) -> Self {
                let op = super::Op::Modify(scaled(modifier));
                self.add_op(DAMAGE_FIELDS, $field, op)
            }
        }
    };
}

stage!("damage", set_damage, override_damage, modify_damage);
stage!("armor", set_armor, override_armor, modify_armor);
stage!(
    "toughness",
    set_toughness,
    override_toughness,
    modify_toughness
);
stage!(
    "armor-effectiveness",
    set_armor_effectiveness,
    override_armor_effectiveness,
    modify_armor_effectiveness
);
stage!(
    "protection",
    set_protection,
    override_protection,
    modify_protection
);
stage!(
    "absorption",
    set_absorption,
    override_absorption,
    modify_absorption
);

impl Hit for PlayerDamage {}
impl Hit for EntityDamage {}

impl<E: Hit> Decisions<E> {
    decide_fn!(
        /// Sets the resistance level.
        set_resistance, DAMAGE_FIELDS, "resistance", value Set(u32) => |v| Value::Int(i64::from(v)));
}

/// A thousandth as a number.
#[expect(clippy::cast_precision_loss, reason = "bounded game numbers")]
pub(super) fn real(v: i64) -> f32 {
    v as f32 / 1000.0
}

pub(super) fn damage(d: pe::DamageRequest) -> Raised {
    Raised::PlayerDamage(PlayerDamage {
        player: PlayerHandle::from_wit(d.player),
        attacker: d.attacker.map(PlayerHandle::from_wit),
        attacker_mob: d.attacker_mob.map(target_entity),
        kind: d.kind,
        damage: real(d.damage),
        armor: real(d.armor),
        toughness: real(d.toughness),
        armor_effectiveness: real(d.armor_effectiveness),
        resistance: u32::try_from(d.resistance).unwrap_or(0),
        protection: real(d.protection),
        absorption: real(d.absorption),
    })
}
