//! What plugins decide about a player's items: `orewyn:player/drop-item`, `pickup-item`,
//! `consume-item` and `damage-item`
//! ([ADR-0361](../../../../docs/adr/ADR-0361-item-events-hold-the-act-back.md)). What no
//! plugin watches happens at once. What one watches changes nothing until the event is applied,
//! so a cancel has nothing to undo but what the client did on its own.

mod apply;
mod hold;
mod split;

use std::collections::{BTreeMap, BTreeSet};

use crate::model::item::{ItemStack, SlotClick};

use crate::kernel::events::wire::{ItemActKind, ItemCall};
use crate::kernel::hunger::Eating;
use crate::kernel::split::Numbers;
use crate::kernel::store::EntityId;

pub(crate) const DROP: &str = "orewyn:player/drop-item";
pub(crate) const PICKUP: &str = "orewyn:player/pickup-item";
pub(crate) const CONSUME: &str = "orewyn:player/consume-item";
pub(crate) const DAMAGE: &str = "orewyn:player/damage-item";

/// Ticks before a player is asked again about an item whose pickup was refused, so that one
/// that lies in reach does not raise an event in every tick.
const ASK_AGAIN: u64 = 10;

/// What is thrown, and where from.
#[derive(Debug)]
pub(crate) enum DropFrom {
    /// The drop key, over the held slot.
    Key { slot: usize, all: bool },
    /// A click that throws, which runs again once it is allowed.
    Click(SlotClick),
    /// An item that a creative client threw out of nothing.
    Creative(ItemStack),
    /// Using a bundle, which puts its contents out from this slot.
    Bundle { slot: usize },
}

/// What waits for the plugins.
#[derive(Debug)]
pub(crate) enum Intent {
    Drop(DropFrom),
    Pickup(EntityId),
    Consume(Eating),
    /// The stack as it was, the slot it was in, and the durability to take.
    Damage {
        stack: ItemStack,
        slot: usize,
        cost: u32,
    },
    /// The durability to take from a trident in the air.
    ThrownDamage {
        entity: EntityId,
        cost: u32,
    },
}

/// One thing that waits, and what its event tells.
#[derive(Debug)]
struct Asked {
    player: EntityId,
    item: String,
    count: u8,
    act: ItemActKind,
    intent: Intent,
}

/// Everything that waits.
#[derive(Debug, Default)]
pub(crate) struct ItemEvents {
    /// Held back and not yet raised, by ticket.
    pub(crate) new: Vec<u64>,
    held: BTreeMap<u64, Asked>,
    next: Numbers,
    /// The item entities that a pickup event is about.
    picking: BTreeSet<EntityId>,
    /// The tick from which a refused pickup asks again, by item entity and player.
    refused: BTreeMap<(EntityId, EntityId), u64>,
}

impl ItemEvents {
    fn take(&mut self, call: &ItemCall) -> Option<(EntityId, String, Intent)> {
        self.forget(call.ticket)
    }

    fn forget(&mut self, ticket: u64) -> Option<(EntityId, String, Intent)> {
        let asked = self.held.remove(&ticket)?;
        if let Intent::Pickup(entity) = asked.intent {
            self.picking.remove(&entity);
        }
        Some((asked.player, asked.item, asked.intent))
    }
}
