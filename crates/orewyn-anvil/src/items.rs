//! Item stacks in vanilla's NBT; unknown ones are left out, with a warning ([ADR-0176](../../../docs/adr/ADR-0176-items-in-the-vanilla-format.md)).

use super::block_data;
pub(crate) use components::decode;
pub(crate) use slots::{read_slots, write_slots};
pub(crate) use stack::read_stack;

mod appearance;
mod beacon;
mod book_text;
mod brewing;
mod comparator;
mod components;
mod cooking;
mod crafter;
mod crossbow;
mod data;
mod entity_data;
mod format;
use stack::int;
mod cooldown;
mod display;
mod edits;
mod gateway;
mod held;
mod hive;
mod instrument;
mod jigsaw_block;
mod loot;
mod nested;
mod placed;
pub(crate) mod potion;
mod reach;
mod resists;
mod shoulder;
mod sign;
mod slots;
mod spawner;
mod stack;
mod stored;
mod structure_block;
mod testing;
mod vehicle;

/// The vanilla format of container block entities.
#[derive(Debug, Clone, Copy, Default)]
pub struct VanillaContainers;

#[cfg(test)]
mod tests;
