//! What plugins decide about the ways a player uses an entity or a projectile: leashing,
//! shearing, fishing, shooting, projectile hits, armour stands, frames and paintings, also
//! what breaks with no player behind it, and what an explosion harms
//! ([ADR-0581](../../../../docs/adr/ADR-0581-acts-on-entities-and-projectiles-are-held-back.md)).
//! What no plugin watches happens at once. What one watches changes nothing until the event is
//! applied, which does the act again against what there is then.

mod apply;
mod hold;
mod split;

use std::collections::BTreeMap;

use crate::kernel::entities::leash::Leashing;
use crate::kernel::events::wire::EntityAct;
use crate::kernel::explosion::Blasted;
use crate::kernel::placed::{PlacedChange, Unprompted};
use crate::kernel::projectiles::{Draw, Impacted};
use crate::kernel::split::Numbers;
use crate::kernel::store::EntityId;
use crate::model::item::ItemStack;
use crate::model::{Hand, UseOnBlock};

pub(crate) use crate::kernel::events::wire::{FISH, PLACE_HANGING, PROJECTILE_HIT, SHEAR, SHOOT};

/// The item in a hand as a player used it, which must still be there when the act is done.
#[derive(Debug, Clone)]
pub(crate) struct Held {
    pub hand: Hand,
    pub hotbar: u8,
    pub item: String,
}

/// What to do when the plugins allow an act.
#[derive(Debug)]
pub(crate) enum Intent {
    Leash(Leashing),
    Shear {
        target: EntityId,
        held: Held,
    },
    Cast {
        held: Held,
        look: [f32; 2],
    },
    Reel {
        held: Held,
    },
    Bite,
    /// The bobber hooks an entity.
    Hook,
    Miss,
    Throw {
        held: Held,
        look: [f32; 2],
    },
    Release {
        draw: Draw,
        ticks: u64,
        look: [f32; 2],
    },
    Impact(Box<Impacted>),
    Placed(PlacedChange),
    Break(Unprompted),
    Blast(Blasted),
    Hang {
        used: Box<UseOnBlock>,
        hotbar: u8,
        item: String,
        creative: bool,
    },
}

/// What a plugin decided beyond the cancel.
#[derive(Debug, Default)]
pub(crate) struct Decided {
    /// The stacks of `drops` or `catch`.
    pub drops: Option<Vec<ItemStack>>,
    pub experience: Option<u32>,
    /// Blocks per tick.
    pub speed: Option<f64>,
}

/// An act that is about to be held back.
#[derive(Debug)]
pub(crate) struct Asking {
    /// Who acts; `None` for a projectile that no player shot.
    pub player: Option<EntityId>,
    pub world: String,
    pub act: EntityAct,
    pub intent: Intent,
    /// The stacks that `drops` or `catch` name.
    pub loot: Vec<ItemStack>,
}

/// Everything that waits.
#[derive(Debug, Default)]
pub(crate) struct EntityActs {
    /// Held back and not yet raised, by ticket.
    new: Vec<u64>,
    held: BTreeMap<u64, Asking>,
    next: Numbers,
    /// The allowed act that is being done, with what was decided.
    passing: Option<(&'static str, Decided)>,
}

/// Items by their IDs, one entry for each, as `drops` and `catch` name them.
pub(crate) fn totals(stacks: &[ItemStack]) -> Vec<(String, u32)> {
    let mut out: Vec<(String, u32)> = Vec::new();
    for stack in stacks {
        let count = u32::from(stack.count);
        match out.iter_mut().find(|(item, _)| *item == stack.kind.name) {
            Some((_, total)) => *total += count,
            None => out.push((stack.kind.name.clone(), count)),
        }
    }
    out
}
