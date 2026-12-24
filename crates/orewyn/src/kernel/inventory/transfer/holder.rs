//! The slots of one container as items move into and out of them, with the rules of each side
//! (`WorldlyContainer`).

use orewyn_shared::world::behaviour::{Pos, Side};

use super::Store;
use crate::kernel::inventory::container::Kind;
use crate::model::item::{ContainerData, ItemStack};

/// The slots of a furnace.
const INPUT: usize = 0;
const FUEL: usize = 1;
const OUTPUT: usize = 2;

pub(super) struct Holder {
    pub kind: Kind,
    /// Each block of the container, with what it held and the number of its slots.
    halves: Vec<(Pos, ContainerData, usize)>,
    pub slots: Vec<Option<ItemStack>>,
}

impl Holder {
    pub(super) fn at<S: Store + ?Sized>(store: &mut S, pos: Pos) -> Option<Self> {
        let (kind, at) = store.container(pos)?;
        let size = usize::from(kind.entity()?.1);
        let halves: Vec<_> = at.iter().map(|&p| (p, store.read(p), size)).collect();
        let mut slots = vec![None; size * halves.len()];
        for (half, (_, data, _)) in halves.iter().enumerate() {
            for (slot, stack) in &data.items {
                if let Some(s) = slots.get_mut(half * size + usize::from(*slot)) {
                    *s = Some(stack.clone());
                }
            }
        }
        Some(Self {
            kind,
            halves,
            slots,
        })
    }

    pub(super) fn is_empty(&self) -> bool {
        self.slots.iter().all(Option::is_none)
    }

    /// Whether every slot that `face` reaches holds as much as it can.
    pub(super) fn is_full(&self, face: Side) -> bool {
        self.reached(face).all(|slot| {
            self.slots[slot]
                .as_ref()
                .is_some_and(|s| s.count >= s.kind.max_stack)
        })
    }

    /// The slots that items reach through `face`, in the order that they are tried.
    pub(super) fn reached(&self, face: Side) -> impl Iterator<Item = usize> + use<> {
        let sided: Option<&[usize]> = match (self.kind, face) {
            (Kind::Furnace(_), Side::Down) => Some(&[OUTPUT, FUEL]),
            (Kind::Furnace(_), Side::Up) => Some(&[INPUT]),
            (Kind::Furnace(_), _) => Some(&[FUEL]),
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
            _ => true,
        }
    }

    fn accepts(&self, slot: usize, stack: &ItemStack) -> bool {
        match self.kind {
            Kind::Shulker => !stack.kind.name.ends_with("shulker_box"),
            Kind::Furnace(_) if slot == OUTPUT => false,
            Kind::Furnace(_) if slot == FUEL => {
                let bucket = |s: &ItemStack| &*s.kind.name == "minecraft:bucket";
                stack.kind.fuel > 0
                    || bucket(stack) && !self.slots[FUEL].as_ref().is_some_and(bucket)
            }
            _ => true,
        }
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

    /// Keeps the blocks whose slots changed.
    pub(super) fn save<S: Store + ?Sized>(&mut self, store: &mut S) {
        let mut first = 0;
        for (pos, data, size) in &mut self.halves {
            let items: Vec<(u8, ItemStack)> = self.slots[first..first + *size]
                .iter()
                .enumerate()
                .filter_map(|(i, s)| Some((u8::try_from(i).ok()?, s.clone()?)))
                .collect();
            first += *size;
            if items != data.items {
                data.items = items;
                store.write(*pos, self.kind, data);
            }
        }
    }
}
