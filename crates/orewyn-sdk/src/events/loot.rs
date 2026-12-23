//! The event that asks for loot table edits.

use super::{Event, Raised};

/// `orewyn:loot/load`: the loot tables are ready for edits, in the first tick and
/// after each reload. Instance-scope plugins get it; react to it with
/// `#[orewyn::react("orewyn:loot/load")]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LootLoad;

impl Event for LootLoad {
    const NAME: &'static str = "orewyn:loot/load";

    fn from_raised(raised: &Raised) -> Option<&Self> {
        match raised {
            Raised::LootLoad(e) => Some(e),
            _ => None,
        }
    }
}
