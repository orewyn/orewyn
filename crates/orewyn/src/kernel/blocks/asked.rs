//! What plugins decide about the blocks that players break and place: `orewyn:player/break-block`
//! and `place-block`
//! ([ADR i0511](../../../../../docs/adr/i0511-break-and-place-events-hold-the-act-back.md)).
//! What no plugin watches happens at once. What one watches changes nothing until the event is
//! applied, so a cancel has nothing to undo but what the client did on its own.

mod apply;
mod hold;

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::Pos;

use crate::model::item::ItemStack;

use crate::kernel::events::wire::BuildAct;
use crate::kernel::store::EntityId;

pub(crate) const BREAK_BLOCK: &str = "orewyn:player/break-block";
pub(crate) const PLACE_BLOCK: &str = "orewyn:player/place-block";

/// What a survival player pays for a break, and whether it drops loot.
#[derive(Debug, Clone, Copy)]
pub(super) struct Mined {
    pub harvests: bool,
    pub hardness: f32,
}

/// The blocks that a use of an item places.
#[derive(Debug)]
pub(super) struct Placing {
    pub hotbar: u8,
    pub creative: bool,
    /// The item as it was.
    pub held: ItemStack,
    pub states: Vec<(Pos, u32)>,
}

#[derive(Debug)]
enum Intent {
    Break {
        pos: Pos,
        /// `None` in creative mode.
        mined: Option<Mined>,
        /// The hotbar slot and what it held, with which the loot was rolled.
        slot: u8,
        tool: Option<ItemStack>,
        loot: Vec<ItemStack>,
    },
    Place(Placing),
}

/// One thing that waits.
#[derive(Debug)]
struct Waiting {
    player: EntityId,
    /// Each block that changes: where, the state it has and the state it gets.
    updates: Vec<(Pos, u32, u32)>,
    act: BuildAct,
    intent: Intent,
}

/// Everything that waits.
#[derive(Debug, Default)]
pub(crate) struct Asked {
    /// Held back and not yet raised, by ticket.
    new: Vec<u64>,
    held: BTreeMap<u64, Waiting>,
    next: u64,
}

impl Asked {
    /// Whether something of the player waits: the client's sequence number is acknowledged
    /// only afterwards, so that it does not undo its own prediction in between.
    pub(super) fn waits(&self, player: EntityId) -> bool {
        self.held.values().any(|w| w.player == player)
    }

    /// Whether a block at one of these places waits already.
    fn covers(&self, world_of: impl Fn(EntityId) -> bool, updates: &[(Pos, u32, u32)]) -> bool {
        self.held
            .values()
            .filter(|w| world_of(w.player))
            .flat_map(|w| &w.updates)
            .any(|(p, ..)| updates.iter().any(|(q, ..)| p == q))
    }
}
