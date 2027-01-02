//! Vanilla combat rules for any living entity, as pure functions on plain
//! state ([ADR-0166](../../../../docs/adr/ADR-0166-pure-combat-rules.md)).
//!
//! Nothing here knows a player connection, a packet or an event. The caller
//! owns the entities, asks for a [`PendingHit`], lets an event change its
//! [`DamageStages`], and applies it. Every random draw comes from the caller,
//! so the same input gives the same result.
//!
//! Numbers that are in `data/vanilla` (damage types, their tags, enchantment
//! values) are read by [`CombatData::load`]. The rest are tables that
//! match vanilla 26.4.1.

mod attack;
mod changed;
mod damage;
mod data;
mod death;
mod effect_tick;
mod enchant;
mod experience;
mod exposure;
mod food;
mod foods;
pub mod harness;
mod items;
mod knockback;
mod living;
pub(crate) use living::narrow;
mod potions;
mod shield;
mod source;
mod stages;

pub use crate::model::{Effect, EffectInstance, Effects, INFINITE};
pub use crate::model::{Experience, points_for_next_level};
pub(crate) use attack::enchanted;
pub use attack::{
    ATTACK_EXHAUSTION, Aabb, AttackState, Swing, in_sweep_range, sweep_damage, swing,
};
pub(crate) use changed::Changed;
pub use damage::{Outcome, PendingHit, Stance};
pub use data::{CombatData, DataError};
pub use death::death_message;
pub(crate) use effect_tick::Modify;
pub use effect_tick::{Attribute, EffectAction};
pub use enchant::{Enchant, Enchantment, EnchantmentValues, Shooting, works_in};
pub use experience::{death_experience, orb_values};
pub(crate) use exposure::DROWNS_AT;
pub use exposure::{Burst, Exposure, Harm, MAX_AIR, MAX_FROZEN, Surroundings};
pub use food::{FoodData, Travel, jump_exhaustion, travel_exhaustion};
pub use foods::{Food, food};
pub use items::{ArmorStats, WeaponStats, armed_damage, armor, weapon};
pub use knockback::{ATTACK_DEFAULT, cos, knockback, sin};
pub use living::{Equipment, Living, Traits, fall_damage};
pub use potions::{Potion, asked_effect, splash_duration, splash_scale};
pub use shield::{BLOCK_DELAY_TICKS, ShieldBlock};
pub use source::{
    ArrowShot, Cause, DamageKind, DamageTag, DamageType, Difficulty, Scaling, Source,
};
pub use stages::{DamageStages, Resolved};
