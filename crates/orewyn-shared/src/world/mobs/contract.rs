//! What crosses `orewyn:mobs/api`, with its byte form. This is what the mobs of a provider are,
//! what many mobs of a world sense in one tick, and what each of them does.

use alloc::string::String;
use alloc::vec::Vec;

use super::{ANY_CLICK, MobForage, MobPeer, MobPlayer, MobRules, Monster, Mount, are_item_names};

mod action;
mod attack;
mod items;
mod mount;
mod parts;
mod rules;
mod senses;
mod spawns;
mod types;

pub use action::MobAnswer;
pub use senses::{MobBatch, MobSense};
pub use spawns::{ListedMob, SpawnList, SpawnPlace};

/// The `max_health` of a type.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MobHealth {
    /// That of a wild one, or of any that cannot be tamed.
    pub wild: f32,
    /// That of a tamed one.
    pub tamed: f32,
}

/// What a provider answers for one type of mob that it runs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MobType {
    /// The type, without `minecraft:`.
    pub kind: String,
    /// The items that a mob of the type breeds and grows by.
    pub eats: Vec<String>,
    /// Its `max_health`. `None` is for one that cannot be hurt.
    pub health: Option<MobHealth>,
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
    /// How it breeds, is tamed and sheared, grazes and lays, and what gear it spawns with.
    pub rules: MobRules,
    /// The loose items that its mind is told of and can take, as `namespace:name`.
    pub wants: Vec<String>,
    /// The items that a player can click it with and get an answer of its mind.
    /// [`EMPTY_HAND`](super::EMPTY_HAND) is an empty hand, and [`ANY_CLICK`] is every
    /// item and the empty hand.
    pub clicks: Vec<String>,
    /// How players ride it. `None` is for one that nobody rides.
    pub mount: Option<Mount>,
}

impl MobType {
    /// Whether every number and name is one that the core takes.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        self.rules.is_valid() && are_item_names(&self.wants) && are_item_names(&self.clicks)
    }

    /// Whether a click with `item` goes to the mind.
    #[must_use]
    pub fn answers(&self, item: &str) -> bool {
        self.clicks
            .iter()
            .any(|with| with == item || with == ANY_CLICK)
    }
}

#[cfg(test)]
mod tests;
