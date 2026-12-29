//! The slots of a screen: read from where they are kept, written back and shown.

use crate::model::item::{ContainerData, CookingSlot, ItemStack};
use orewyn_shared::world::behaviour::Pos;

use super::click::{Rule, Slot};
use super::container::Kind;
use super::layout::{Layout, Open, SlotRef};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The changed slots of one block.
type Changes = Vec<(usize, Option<ItemStack>)>;

impl State {
    fn read_slot(&self, player: EntityId, at: SlotRef) -> Option<ItemStack> {
        let inventory = self.inventories.players.get(&player)?;
        let slot = |list: &[Option<ItemStack>], i: usize| list.get(i).cloned().flatten();
        match at {
            SlotRef::Own(i) => slot(&inventory.own, i),
            SlotRef::Ender(i) => slot(&inventory.ender, i),
            SlotRef::Table(i) => slot(&inventory.table, i),
            SlotRef::Menu(i) => slot(&inventory.menu.as_ref()?.slots, i),
            SlotRef::Cart(i) => {
                let open = inventory.open.as_ref()?;
                slot(&self.vehicle_slots(open), i)
            }
            SlotRef::Block(pos, i) => {
                let world = &inventory.open.as_ref()?.world;
                let data = self.read_container(world, pos);
                data.items
                    .into_iter()
                    .find(|s| usize::from(s.0) == i)
                    .map(|s| s.1)
            }
        }
    }

    /// The stacks of a screen with their rules, each block entity read once.
    pub(super) fn assemble(
        &self,
        player: EntityId,
        open: Option<&Open>,
        layout: &Layout,
    ) -> Vec<Slot> {
        let mut blocks: Vec<(Pos, Vec<Option<ItemStack>>)> = Vec::new();
        if let Some(open) = open
            && let Some((_, size)) = open.kind.entity()
        {
            for &pos in &open.at {
                blocks.push((pos, self.container_slots(&open.world, pos, size)));
            }
        }
        let disabled = open.map_or(0, |o| self.disabled_slots(o));
        // Read once, as the blocks are.
        let cart = open.map_or_else(Vec::new, |o| self.vehicle_slots(o));
        let worn = open.map_or_else(Default::default, |o| self.mount_rules(o));
        layout
            .slots
            .iter()
            .map(|(at, rule)| {
                let (at, mut rule) = (*at, rule.clone());
                if let (SlotRef::Cart(i), Some(of_mount)) = (at, worn.as_ref())
                    && let Some(own) = of_mount.get(i)
                {
                    rule = own.clone();
                }
                // A disabled slot of a crafter takes nothing.
                // Only a crafter has any, and its slots are numbered below 16.
                if matches!(at, SlotRef::Block(_, i) if i < 16 && disabled & 1 << i != 0) {
                    rule = Rule::Output;
                }
                let stack = match at {
                    SlotRef::Block(pos, i) => blocks
                        .iter()
                        .find(|b| b.0 == pos)
                        .and_then(|b| b.1.get(i).cloned().flatten()),
                    SlotRef::Cart(i) => cart.get(i).cloned().flatten(),
                    at => self.read_slot(player, at),
                };
                Slot { stack, rule }
            })
            .collect()
    }

    /// Writes changed slots where they are kept. Returns the blocks whose contents changed.
    pub(super) fn write_back(
        &mut self,
        player: EntityId,
        open: Option<&Open>,
        changed: Vec<(SlotRef, Option<ItemStack>)>,
    ) -> Vec<Pos> {
        let mut blocks: Vec<(Pos, Changes)> = Vec::new();
        let mut cart: Changes = Vec::new();
        let inventory = self.inventory(player);
        for (at, stack) in changed {
            let slot = match at {
                SlotRef::Cart(i) => {
                    cart.push((i, stack));
                    continue;
                }
                SlotRef::Own(i) => inventory.own.get_mut(i),
                SlotRef::Ender(i) => inventory.ender.get_mut(i),
                SlotRef::Table(i) => inventory.table.get_mut(i),
                SlotRef::Menu(i) => inventory.menu.as_mut().and_then(|m| m.slots.get_mut(i)),
                SlotRef::Block(pos, i) => {
                    if let Some(b) = blocks.iter_mut().find(|b| b.0 == pos) {
                        b.1.push((i, stack));
                    } else {
                        blocks.push((pos, vec![(i, stack)]));
                    }
                    continue;
                }
            };
            if let Some(slot) = slot {
                *slot = stack;
            }
        }
        let Some(open) = open else {
            return Vec::new();
        };
        self.set_vehicle_slots(player, open, &cart);
        for (pos, changes) in &blocks {
            let mut data = self.read_container(&open.world, *pos);
            if matches!(open.kind, Kind::Furnace(_)) {
                self.pay_if_taken(player, *pos, &mut data, changes);
            }
            if open.kind == Kind::Brewing {
                self.brewed_deeds(player, &data, changes);
            }
            self.set_container_slots(&open.world, *pos, open.kind, data, changes);
        }
        blocks.into_iter().map(|b| b.0).collect()
    }

    /// Puts changed slots of one block into what it held, and keeps that.
    pub(super) fn set_container_slots(
        &mut self,
        world: &str,
        pos: Pos,
        kind: Kind,
        mut data: ContainerData,
        changes: &[(usize, Option<ItemStack>)],
    ) {
        change_slots(&mut data, changes);
        self.put_contents(world, pos, kind, &data);
    }
}

/// Puts the new content of each changed slot into `data`, in slot order.
pub(crate) fn change_slots(data: &mut ContainerData, changes: &[(usize, Option<ItemStack>)]) {
    for (i, stack) in changes {
        // Other food on a campfire cooks from the beginning.
        let held = data.items.iter().find(|s| usize::from(s.0) == *i);
        if held.map(|s| s.1.kind.id) != stack.as_ref().map(|s| s.kind.id)
            && let Some(place) = data.campfire.get_mut(*i)
        {
            *place = CookingSlot::default();
        }
        data.items.retain(|s| usize::from(s.0) != *i);
        if let (Ok(i), Some(stack)) = (u8::try_from(*i), stack) {
            data.items.push((i, stack.clone()));
        }
    }
    data.items.sort_by_key(|s| s.0);
}
