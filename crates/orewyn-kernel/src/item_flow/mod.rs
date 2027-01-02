//! `orewyn:world/item-flow`: each item that is made, destroyed or moved between owners
//! ([ADR-0487](../../../../docs/adr/ADR-0487-item-flow-is-a-count-of-the-owners.md)).
//!
//! While a plugin listens, the end of each tick counts what every owner holds and compares that
//! with the last count. What the counts differ by is the flow, so the sum of the events is what
//! is there. The places that act only name a cause.

mod census;
mod crafted;
mod diff;
mod split;
mod tally;

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;
use uuid::Uuid;

use crate::kernel::events::chain::New;
use crate::kernel::events::wire::Body;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

/// The event.
const ITEM_FLOW: &str = "orewyn:world/item-flow";

/// Who holds items.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Holder {
    /// A player: inventory, ender chest, cursor, open station and plugin menu.
    Player(Uuid),
    /// A dropped item, a projectile, a minecart, a boat, an armour stand or a frame.
    Entity(Uuid),
    /// A block that holds items.
    Block(String, Pos),
}

/// Why a count changed. The numbers cross to the plugins: add at the end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Cause {
    Moved,
    PickedUp,
    Dropped,
    Death,
    Other,
    Loaded,
    Unloaded,
    Mined,
    Loot,
    Crafted,
    Smelted,
    Used,
    Command,
    Plugin,
    Creative,
    Despawned,
    Destroyed,
}

impl Cause {
    /// Whether what changed for this cause may have gone to, or come from, another owner.
    /// The others make or destroy.
    const fn moves(self) -> bool {
        matches!(
            self,
            Self::Moved | Self::PickedUp | Self::Dropped | Self::Death | Self::Other
        )
    }
}

/// What makes two items the same here: the ID, and a hash of the changed components, 0 for
/// none. Damage is left out, so that wear is no flow.
pub(crate) type Item = (Arc<str>, u64);

/// What the kernel keeps about the flow of items.
#[derive(Debug, Default)]
pub(crate) struct ItemFlow {
    /// Whether a plugin listened at the end of the last tick.
    on: bool,
    /// The causes named in this tick, by owner and item ID; `None` for all of its items.
    notes: BTreeMap<(Holder, Option<Arc<str>>), Cause>,
    /// What the game made of one item out of something else in this tick, by item ID. It is
    /// the cause of as many gains that nothing else explains, and no more.
    made: BTreeMap<Arc<str>, (Cause, u32)>,
    /// Why the item entities that spawn now are new.
    spawning: Option<Cause>,
    last: census::Census,
    /// The events of the last count, for the next tick.
    pub(crate) out: Vec<New>,
}

impl ItemFlow {
    /// Names why `item` of `holder`, or each of its items, changes in this tick.
    // ponytail: one cause for each owner and item in a tick; the last one wins. Upgrade path:
    // a cause on each change, once an inventory has one way to write it.
    pub(crate) fn note(&mut self, holder: Holder, item: Option<&str>, cause: Cause) {
        if self.on {
            self.notes.insert((holder, item.map(Arc::from)), cause);
        }
    }

    /// Counts `count` of `item` as made for `cause`: a filled bucket, a remainder, the
    /// output of a dispenser. Unlike [`Self::note`], it leaves moves alone.
    pub(crate) fn made(&mut self, item: &str, count: u32, cause: Cause) {
        if self.on {
            let made = self.made.entry(Arc::from(item)).or_insert((cause, 0));
            *made = (cause, made.1 + count);
        }
    }

    /// Takes note of an item entity that just spawned.
    pub(crate) fn spawned(&mut self, uuid: Uuid) {
        if let Some(cause) = self.spawning {
            self.note(Holder::Entity(uuid), None, cause);
        }
    }

    fn cause(&self, holder: &Holder, item: &Arc<str>) -> Option<Cause> {
        let named = (holder.clone(), Some(Arc::clone(item)));
        self.notes
            .get(&named)
            .or_else(|| self.notes.get(&(holder.clone(), None)))
            .copied()
    }
}

impl State {
    /// Names why the items of a player change in this tick.
    pub(crate) fn player_flow(&mut self, player: EntityId, item: Option<&str>, cause: Cause) {
        if self.inventories.flow.on
            && let Some(uuid) = self.uuid_of(player)
        {
            self.inventories
                .flow
                .note(Holder::Player(uuid), item, cause);
        }
    }

    /// Whether items are counted now, so that a cause is worth working out.
    pub(crate) const fn flowing(&self) -> bool {
        self.inventories.flow.on
    }

    /// Counts a stack as made for `cause`. What is inside it was there before, and only
    /// moves with it.
    pub(crate) fn made_flow(&mut self, stack: &ItemStack, cause: Cause) {
        let count = u32::from(stack.count);
        self.inventories.flow.made(&stack.kind.name, count, cause);
    }

    /// Counts a stack that a command made, with what is inside it.
    pub(crate) fn command_made(&mut self, stack: &ItemStack) {
        if self.inventories.flow.on {
            // A plugin that summons says so with `making`.
            let cause = self.inventories.flow.spawning.unwrap_or(Cause::Command);
            for ((item, _), count) in tally::count(&self.inventories.data, [stack]) {
                self.inventories.flow.made(&item, count, cause);
            }
        }
    }

    /// Counts what a command wrote into the block at `pos` as its doing.
    pub(crate) fn command_filled(&mut self, world: &str, pos: Pos) {
        if self.inventories.flow.on && self.container_at(world, pos).is_some() {
            for (_, stack) in self.read_container(world, pos).items {
                self.command_made(&stack);
            }
        }
    }

    /// Names why the items of a block change in this tick.
    pub(crate) fn block_flow(&mut self, world: &str, pos: Pos, item: Option<&str>, cause: Cause) {
        if self.inventories.flow.on {
            let holder = Holder::Block(world.to_owned(), pos);
            self.inventories.flow.note(holder, item, cause);
        }
    }

    /// Names an item entity as destroyed: burnt, blown up or struck.
    pub(crate) fn entity_destroyed(&mut self, id: EntityId) {
        if let Some(e) = self.entities.all.get(&id) {
            self.inventories
                .flow
                .note(Holder::Entity(e.uuid), None, Cause::Destroyed);
        }
    }

    /// Runs `act`, which drops items that are new for `cause`.
    pub(crate) fn making(&mut self, cause: Cause, act: impl FnOnce(&mut Self)) {
        let before = self.inventories.flow.spawning.replace(cause);
        act(self);
        self.inventories.flow.spawning = before;
    }

    /// The events of what the last count found.
    pub(crate) fn item_flow_events(&mut self) -> Vec<New> {
        std::mem::take(&mut self.inventories.flow.out)
    }

    /// Counts the items at the end of a tick, if a plugin listens.
    pub(crate) fn count_item_flow(&mut self) {
        if !self.watched(ITEM_FLOW) {
            self.inventories.flow = ItemFlow::default();
            return;
        }
        let mut last = std::mem::take(&mut self.inventories.flow.last);
        let now = self.item_census(std::mem::take(&mut last.blocks));
        let flows = diff::flows(&last, &now, &self.inventories.flow, &self.inventories.data);
        let events = flows
            .into_iter()
            .map(|flow| New {
                event: ITEM_FLOW.into(),
                body: Body::Custom(flow.payload()),
                world: self.world_names.share(&flow.world),
                reply: None,
            })
            .collect();
        self.inventories.flow = ItemFlow {
            on: true,
            notes: BTreeMap::new(),
            made: BTreeMap::new(),
            spawning: None,
            last: now,
            out: events,
        };
    }
}
