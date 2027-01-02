//! What plugins decide about a player's other acts: `orewyn:player/step-on-block`,
//! `edit-sign`, `edit-book`, `take-lectern-book`, `enchant-item`, `experience` and `creative-text`
//! ([ADR-0580](../../../../docs/adr/ADR-0580-interact-and-more-player-acts.md)). As for
//! blocks and items, what no plugin watches happens at once, and what one watches changes
//! nothing until the event is applied.

mod apply;
mod book;
mod creative;
mod experience;
mod name;
mod raise;
mod sign;
mod split;
mod step;

pub(crate) use step::STEP;

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::events::wire::PlayerAct;
use crate::kernel::inventory::Open;
use crate::kernel::split::Numbers;
use crate::kernel::store::EntityId;
use crate::model::item::ItemStack;

/// What it takes to do an act once it is allowed.
#[derive(Debug)]
pub(crate) enum Intent {
    /// Press the plate or wire, which the player is left out of until now.
    Press,
    /// Turn the farmland to dirt.
    Trample,
    Sign,
    /// The number of the anvil's screen.
    Rename(i32),
    /// The book as it was.
    Book(ItemStack),
    /// The lectern screen that was open.
    TakeBook(Open),
    /// The table's screen, and the item as it was.
    Enchant {
        open: Open,
        item: ItemStack,
    },
    Experience,
    /// A stack of a creative client, for the slot `at` or to be dropped.
    Creative {
        at: Option<usize>,
        stack: ItemStack,
        /// What the slot held when the client set it.
        before: Option<ItemStack>,
    },
}

/// One act that waits.
#[derive(Debug)]
pub(crate) struct Waiting {
    player: EntityId,
    act: PlayerAct,
    intent: Intent,
}

/// What plugins said of a plate or wire that a player is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Standing {
    Waiting,
    Allowed,
    Refused,
}

/// Everything that waits.
#[derive(Debug, Default)]
pub(crate) struct Acts {
    /// Held back and not yet raised, by ticket.
    pub(crate) new: Vec<u64>,
    held: BTreeMap<u64, Waiting>,
    next: Numbers,
    /// The plates and wires that players are on, while a plugin watches steps.
    standing: BTreeMap<(EntityId, Pos), Standing>,
    /// Those of them that the last look found.
    seen: BTreeSet<(EntityId, Pos)>,
    /// The stacks with texts that left a slot of a creative player.
    given: creative::Given,
}

impl Acts {
    pub(crate) fn hold(&mut self, player: EntityId, act: PlayerAct, intent: Intent) {
        let ticket = self.next.take();
        self.new.push(ticket);
        let waiting = Waiting {
            player,
            act,
            intent,
        };
        self.held.insert(ticket, waiting);
    }

    /// Whether an act of this kind waits for the player, so that it is not asked twice.
    pub(crate) fn waits(&self, player: EntityId, event: &str) -> bool {
        self.held
            .values()
            .any(|w| w.player == player && w.act.event() == event)
    }

    /// The levels that the player is about to pay, which it cannot spend twice.
    pub(crate) fn owed_levels(&self, player: EntityId) -> u32 {
        let owed: i64 = self
            .held
            .values()
            .filter(|w| w.player == player)
            .filter_map(|w| match w.act {
                PlayerAct::Experience {
                    amount,
                    levels: true,
                    ..
                } => Some(-amount.min(0)),
                _ => None,
            })
            .sum();
        u32::try_from(owed).unwrap_or(u32::MAX)
    }
}
