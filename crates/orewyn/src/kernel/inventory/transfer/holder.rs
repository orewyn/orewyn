//! The slots of one container as items move into and out of them, with the rules of each side
//! (`WorldlyContainer`).

use std::sync::Arc;

use orewyn_shared::world::behaviour::{Pos, Side};

use super::{Place, Store};
use crate::kernel::inventory::Holding;
use crate::kernel::inventory::container::Kind;
use crate::kernel::inventory::display::is_book;
use crate::model::item::{ContainerData, ItemData, ItemStack};

/// The slots of a brewing stand.
const BOTTLES: core::ops::Range<usize> = 0..3;
const INGREDIENT: usize = 3;
const BREW_FUEL: usize = 4;

/// The slots of a furnace.
const INPUT: usize = 0;
const FUEL: usize = 1;
const OUTPUT: usize = 2;

pub(super) struct Holder {
    pub kind: Kind,
    /// Each part of the container, with what it held and the number of its slots.
    halves: Vec<(Place, ContainerData, usize)>,
    pub slots: Vec<Option<ItemStack>>,
    /// The disabled slots of a crafter.
    disabled: u16,
    /// A plugin runs the station, so its slots take what the plugin may take.
    claimed: bool,
    items: Arc<ItemData>,
}

impl Holder {
    pub(super) fn at<S: Store + ?Sized>(store: &mut S, pos: Pos) -> Option<Self> {
        Self::at_except(store, pos, None)
    }

    /// The container at `pos`, which is not the cart `skip`.
    pub(super) fn at_except<S: Store + ?Sized>(
        store: &mut S,
        pos: Pos,
        skip: Option<u64>,
    ) -> Option<Self> {
        let (kind, at) = store.container(pos, skip)?;
        Some(Self::new(store, kind, &at))
    }

    fn new<S: Store + ?Sized>(store: &mut S, kind: Kind, at: &[Place]) -> Self {
        let size = kind.entity().map_or(0, |e| usize::from(e.1));
        let halves: Vec<_> = at.iter().map(|&p| (p, store.read(p), size)).collect();
        let mut slots = vec![None; size * halves.len()];
        for (half, (_, data, _)) in halves.iter().enumerate() {
            for (slot, stack) in &data.items {
                if let Some(s) = slots.get_mut(half * size + usize::from(*slot)) {
                    *s = Some(stack.clone());
                }
            }
        }
        let disabled = halves.first().map_or(0, |h| h.1.disabled);
        let claimed = matches!(at.first(), Some(&Place::Block(pos)) if store.claimed(pos));
        Self {
            kind,
            halves,
            slots,
            disabled,
            claimed,
            items: store.items(),
        }
    }

    /// The container of a cart that holds items.
    pub(super) fn of_cart<S: Store + ?Sized>(store: &mut S, cart: u64) -> Option<Self> {
        let kind = store.chunks()?.carts.get(cart)?.holds()?;
        Some(Self::new(
            store,
            kind,
            &[Place::Vehicle(Holding::Cart(cart))],
        ))
    }

    /// The number of the minecart that it is, if it is one.
    pub(super) fn cart(&self) -> Option<u64> {
        match self.halves.first() {
            Some((Place::Vehicle(Holding::Cart(cart)), ..)) => Some(*cart),
            _ => None,
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.slots.iter().all(Option::is_none)
    }

    /// Whether every slot that `face` reaches holds as much as it can.
    pub(super) fn is_full(&self, face: Side) -> bool {
        self.reached(face).all(|slot| {
            self.slots[slot]
                .as_ref()
                .is_some_and(|s| s.count >= s.kind.max_stack || self.kind == Kind::Bookshelf)
        })
    }

    /// The slots that items reach through `face`, in the order that they are tried.
    pub(super) fn reached(&self, face: Side) -> impl Iterator<Item = usize> + use<> {
        let sided: Option<&[usize]> = match (self.kind, face) {
            (Kind::Furnace(_), Side::Down) => Some(&[OUTPUT, FUEL]),
            (Kind::Furnace(_), Side::Up) => Some(&[INPUT]),
            (Kind::Furnace(_), _) => Some(&[FUEL]),
            (Kind::Brewing, Side::Down) => Some(&[0, 1, 2, INGREDIENT]),
            (Kind::Brewing, Side::Up) => Some(&[INGREDIENT]),
            (Kind::Brewing, _) => Some(&[0, 1, 2, BREW_FUEL]),
            _ => None,
        };
        let all = if sided.is_none() { self.slots.len() } else { 0 };
        sided.into_iter().flatten().copied().chain(0..all)
    }

    /// Whether the item in `slot` may leave through `face`.
    pub(super) fn gives(&self, slot: usize, face: Side) -> bool {
        match (self.kind, face, &self.slots[slot]) {
            (Kind::Furnace(_), Side::Down, Some(s)) if slot == FUEL => {
                matches!(&*s.kind.name, "minecraft:bucket" | "minecraft:water_bucket")
            }
            // Only the glass bottle that brewing left of an ingredient.
            (Kind::Brewing, Side::Down, Some(s)) if slot == INGREDIENT => {
                &*s.kind.name == "minecraft:glass_bottle"
            }
            _ => true,
        }
    }

    fn accepts(&self, slot: usize, stack: &ItemStack) -> bool {
        match self.kind {
            Kind::Crafter => self.spreads_to(slot, stack),
            Kind::Shulker => !stack.kind.name.ends_with("shulker_box"),
            Kind::Bookshelf => is_book(stack) && self.slots[slot].is_none(),
            Kind::Jukebox => stack.kind.song.is_some() && self.slots[slot].is_none(),
            Kind::Brewing if BOTTLES.contains(&slot) => {
                let takes = || self.items.recipes.brewing.takes_input(stack.kind.id);
                let any = self.claimed && stack.kind.brewing_uses == 0;
                self.slots[slot].is_none() && (any || takes())
            }
            Kind::Brewing if slot == INGREDIENT => {
                self.claimed || self.items.recipes.brewing.takes_reagent(stack.kind.id)
            }
            Kind::Brewing => stack.kind.brewing_uses > 0,
            Kind::Furnace(_) if slot == OUTPUT => false,
            Kind::Furnace(_) if slot == FUEL => {
                let bucket = |s: &ItemStack| &*s.kind.name == "minecraft:bucket";
                stack.kind.fuel > 0
                    || bucket(stack) && !self.slots[FUEL].as_ref().is_some_and(bucket)
            }
            _ => true,
        }
    }

    /// A crafter takes an item only into the enabled slot that holds the fewest of it, so
    /// that hoppers fill a recipe evenly (`CrafterBlockEntity.canPlaceItem`).
    fn spreads_to(&self, slot: usize, stack: &ItemStack) -> bool {
        let enabled = |i: usize| self.disabled & 1 << i == 0;
        let Some(held) = &self.slots[slot] else {
            return enabled(slot);
        };
        let fewer = |i: usize| {
            enabled(i)
                && self.slots[i]
                    .as_ref()
                    .is_none_or(|s| s.count < held.count && s.same_as(stack))
        };
        enabled(slot)
            && held.count < held.kind.max_stack
            && !(slot + 1..self.slots.len()).any(fewer)
    }

    /// Moves as much of `stack` in through `face` as fits, and returns what is left.
    pub(super) fn add(&mut self, mut stack: ItemStack, face: Side) -> Option<ItemStack> {
        for slot in self.reached(face) {
            if !self.accepts(slot, &stack) {
                continue;
            }
            let held = self.slots[slot].as_ref();
            let room = match held {
                None => stack.kind.max_stack,
                Some(h) if h.same_as(&stack) => h.kind.max_stack.saturating_sub(h.count),
                Some(_) => 0,
            };
            // A bookshelf holds one book in each slot, however high the book stacks.
            // A bottle slot holds one, whatever a claimed stand takes into it.
            let bottle = self.kind == Kind::Brewing && BOTTLES.contains(&slot);
            let room = if self.kind == Kind::Bookshelf || bottle {
                room.min(1)
            } else {
                room
            };
            let moved = room.min(stack.count);
            if moved == 0 {
                continue;
            }
            let count = held.map_or(0, |h| h.count) + moved;
            self.slots[slot] = stack.with_count(count);
            stack = stack.with_count(stack.count - moved)?;
        }
        Some(stack)
    }

    /// Takes one item out of `slot`.
    pub(super) fn take_one(&mut self, slot: usize) -> Option<ItemStack> {
        let stack = self.slots[slot].take()?;
        self.slots[slot] = stack.with_count(stack.count - 1);
        stack.with_count(1)
    }

    /// Keeps the parts whose slots changed.
    pub(super) fn save<S: Store + ?Sized>(&mut self, store: &mut S) {
        let mut first = 0;
        for (at, data, size) in &mut self.halves {
            let items: Vec<(u8, ItemStack)> = self.slots[first..first + *size]
                .iter()
                .enumerate()
                .filter_map(|(i, s)| Some((u8::try_from(i).ok()?, s.clone()?)))
                .collect();
            first += *size;
            if items != data.items {
                data.items = items;
                store.write(*at, self.kind, data);
            }
        }
    }
}
