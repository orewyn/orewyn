//! What crosses `orewyn:mobs/api`, with its byte form. This is what the mobs of a provider are,
//! what many mobs of a world sense in one tick, and what each of them does.

use alloc::string::String;
use alloc::vec::Vec;

use super::{MobForage, MobPeer, MobPlayer, MobRules, Monster, Mount};

mod action;
mod attack;
mod mount;
mod parts;
mod rules;
mod senses;
mod spawns;
mod types;

pub use action::MobAnswer;
pub use senses::{MobBatch, MobSense};
pub use spawns::{ListedMob, SpawnList, SpawnPlace};

/// What a provider answers for one type of mob that it runs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MobType {
    /// The type, without `minecraft:`.
    pub kind: String,
    /// The items that a mob of the type breeds and grows by.
    pub eats: Vec<String>,
    /// Its `max_health`, then that of a tamed one. `None` is for one that cannot be hurt.
    pub health: Option<(f32, f32)>,
    /// The `attack_damage` of a mob that turns on whoever hurts it.
    pub bite: Option<f32>,
    /// What it has as a monster.
    pub monster: Option<Monster>,
    /// Whether a player can lead it on a leash.
    pub leashes: bool,
    /// Whether it explodes beside its target.
    pub swells: bool,
    /// The blocks that it gathers nectar from. It is empty for one that lives in no hive.
    pub forages: Vec<String>,
    /// How it breeds, is tamed and sheared, grazes and lays.
    pub rules: MobRules,
    /// How players ride it. `None` is for one that nobody rides.
    pub mount: Option<Mount>,
}

#[cfg(test)]
mod tests;
