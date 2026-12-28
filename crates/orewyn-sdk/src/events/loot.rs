//! The event that asks for loot table edits.

use super::decl::event;

/// `orewyn:loot/load`: the loot tables are ready for edits, in the first tick and
/// after each reload. React to it with
/// `#[orewyn::react("orewyn:loot/load")]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LootLoad;

event! {
    LootLoad => "orewyn:loot/load";
}
