//! What plugins decide about the blocks that players break, place, pour and light:
//! `orewyn:player/break-block`, `place-block`, `use-bucket` and `ignite`
//! ([ADR-0358](../../../../docs/adr/ADR-0358-break-and-place-events-hold-the-act-back.md)).
//! What no plugin watches happens at once. What one watches changes nothing until the event is
//! applied, so a cancel has nothing to undo but what the client did on its own.

mod apply;
pub(crate) use apply::decided_experience;
mod hold;
mod item;
mod split;
mod using;

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::Pos;

use crate::model::item::ItemStack;

use crate::kernel::events::wire::BuildAct;
use crate::kernel::split::Numbers;
use crate::kernel::store::EntityId;

pub(super) use item::ITEM_ON_BLOCK;
pub(super) use using::{Source, USE_BUCKET, Using};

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
        /// The points that the block gives.
        experience: u32,
    },
    Place(Placing),
    Use(Box<Using>),
    ItemOnBlock(Box<item::ItemOnBlock>),
}

/// One thing that waits.
#[derive(Debug)]
struct Waiting {
    player: EntityId,
    /// The client's sequence number of the dig or the use.
    sequence: i32,
    /// Each block that changes: where, the state it has and the state it gets.
    updates: Vec<(Pos, u32, u32)>,
    act: BuildAct,
    intent: Intent,
}

/// Everything that waits.
///
/// `ponytail:` the next action of the tick is computed without what waits, so a placement
/// against a block that waits is refused. Upgrade path: decide within the tick of the use.
#[derive(Debug, Default)]
pub struct Asked {
    /// Held back and not yet raised, by ticket.
    pub(crate) new: Vec<u64>,
    held: BTreeMap<u64, Waiting>,
    next: Numbers,
}

impl Asked {
    /// The lowest sequence number of the player that still waits: only those before it are
    /// acknowledged, so that the client does not undo its own prediction.
    pub(super) fn first_waiting(&self, player: EntityId) -> Option<i32> {
        let theirs = self.held.values().filter(|w| w.player == player);
        theirs.map(|w| w.sequence).min()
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
