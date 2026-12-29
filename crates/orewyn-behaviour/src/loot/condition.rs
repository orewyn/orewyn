//! Loot conditions ([loot](../../../docs/design/loot.md#conditions)).

mod eval;
mod parse;

use crate::vanilla::loot::item::Id;
use crate::vanilla::loot::number::{Float, LevelValue};
use crate::vanilla::loot::predicate::{
    BlockPredicate, Damage, EntityPredicate, ItemPredicate, LocationPredicate,
};

pub(crate) use eval::level_on;
pub(crate) use parse::Predicates;

/// The entity an `entity_properties` condition asks about.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Target {
    This,
    Attacker,
    DirectAttacker,
    /// `target_entity`: the entity that a number is computed for.
    Computed,
}

#[derive(Clone, Debug)]
pub(crate) enum Condition {
    MatchBlock(BlockPredicate),
    SurvivesExplosion,
    EntityProperties(Target, Option<Box<EntityPredicate>>),
    LocationCheck(Option<Box<LocationPredicate>>, [i32; 3]),
    RandomChance(Float),
    RandomChanceEnchanted {
        unenchanted: f32,
        enchanted: LevelValue,
        enchantment: Id,
    },
    TableBonus(Id, Vec<f32>),
    MatchTool(Option<ItemPredicate>),
    KilledByPlayer,
    DamageSource(Option<Box<Damage>>),
    Inverted(Box<Condition>),
    AnyOf(Vec<Condition>),
    AllOf(Vec<Condition>),
}

impl Condition {
    /// Adds the offsets at which this asks the world about a block or a biome. A name
    /// that it referred to was copied into it, so they are all here.
    pub(crate) fn offsets(&self, out: &mut Vec<[i32; 3]>) {
        match self {
            Self::LocationCheck(_, offset) => out.push(*offset),
            Self::Inverted(term) => term.offsets(out),
            Self::AnyOf(terms) | Self::AllOf(terms) => terms.iter().for_each(|t| t.offsets(out)),
            _ => {}
        }
    }
}
