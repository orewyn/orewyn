//! Campfires: food goes on by hand and cooks while the fire is lit, as vanilla's
//! `CampfireBlockEntity` ticks it.
//!
//! `ponytail:` there are no items on the ground, so cooked food stays on the fire until a
//! player takes it with an empty hand or breaks the campfire. Upgrade path: items on the
//! ground of 0.3.0, which vanilla drops it as.

use crate::model::item::{ContainerData, CookingKind, CookingSlot, ItemStack};
use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::container::Kind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Ticks between two writes of the progress into the block entity.
const WRITE_EVERY: u64 = 20;

fn at(data: &ContainerData, place: usize) -> Option<&ItemStack> {
    let items = data.items.iter();
    items
        .map(|(i, s)| (usize::from(*i), s))
        .find(|i| i.0 == place)
        .map(|i| i.1)
}

/// Whether some food still has to cook.
fn busy(data: &ContainerData) -> bool {
    data.campfire.iter().any(|s| s.total > 0)
}

impl State {
    /// A use of a campfire: cookable food in the hand goes on a free place, an empty hand
    /// takes what is done. Returns whether the campfire answered.
    pub(crate) fn use_campfire(&mut self, player: EntityId, pos: Pos, hotbar: u8) -> bool {
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        if !matches!(self.container_at(&world, pos), Some((Kind::Campfire, _))) {
            return false;
        }
        match self.inventory(player).hotbar(hotbar).cloned() {
            Some(held) => self.put_food(player, &world, pos, hotbar, &held),
            None => self.take_food(player, &world, pos),
        }
    }

    fn put_food(
        &mut self,
        player: EntityId,
        world: &str,
        pos: Pos,
        hotbar: u8,
        held: &ItemStack,
    ) -> bool {
        let recipes = &self.inventories.data.recipes;
        let key = (CookingKind::Campfire, held.kind.id);
        let Some(time) = recipes.cooking.get(&key).map(|r| r.time) else {
            return false;
        };
        let mut data = self.read_container(world, pos);
        let free = (0..data.campfire.len()).find(|i| at(&data, *i).is_none());
        let (Some(place), Some(one)) = (free, held.with_count(1)) else {
            // A full campfire takes nothing, and the food is not placed as a block.
            return true;
        };
        let (Ok(slot), Some(cooking)) = (u8::try_from(place), data.campfire.get_mut(place)) else {
            return true;
        };
        *cooking = CookingSlot {
            cooked: 0,
            total: time,
        };
        data.items.push((slot, one));
        data.items.sort_by_key(|i| i.0);
        if self.game_mode(player) != crate::model::GameMode::Creative {
            self.inventory(player).use_one(hotbar);
            self.show_window(player);
        }
        self.custom(player, "minecraft:interact_with_campfire", 1);
        self.wake_campfire(world, pos, data);
        self.show_block_entity(world, pos);
        true
    }

    fn take_food(&mut self, player: EntityId, world: &str, pos: Pos) -> bool {
        let mut data = self.read_container(world, pos);
        let cooking = data.campfire;
        let done = |i: u8| cooking.get(usize::from(i)).is_some_and(|s| s.total == 0);
        let (taken, left): (Vec<_>, Vec<_>) = std::mem::take(&mut data.items)
            .into_iter()
            .partition(|i| done(i.0));
        data.items = left;
        if taken.is_empty() {
            return false;
        }
        for (_, stack) in taken {
            self.store_or_drop(player, stack);
        }
        self.show_window(player);
        self.wake_campfire(world, pos, data);
        self.show_block_entity(world, pos);
        true
    }

    /// Writes a campfire and ticks it while food has to cook.
    pub(crate) fn wake_campfire(&mut self, world: &str, pos: Pos, data: ContainerData) {
        self.write_container(world, pos, Kind::Campfire, &data);
        let key = (world.to_owned(), pos);
        if busy(&data) {
            self.inventories.campfires.insert(key, data);
        } else {
            self.inventories.campfires.remove(&key);
        }
    }

    /// Sends the block entity again to the clients that see the block.
    fn show_block_entity(&mut self, world: &str, pos: Pos) {
        let entities = self.blocks.entities.entry(world.to_owned()).or_default();
        entities.insert(pos);
    }

    fn is_lit(&self, world: &str, pos: Pos) -> bool {
        let lit = self.chunks.get(world).and_then(|chunks| {
            let state = chunks.registry()?.state(chunks.state(pos)?)?;
            state.properties.iter().find(|p| &*p.0 == "lit")
        });
        lit.is_some_and(|p| &*p.1 == "true")
    }

    /// Advances every campfire with food on it by a tick.
    pub(crate) fn tick_campfires(&mut self) {
        let keys: Vec<(String, Pos)> = self.inventories.campfires.keys().cloned().collect();
        for key in keys {
            let Some(mut data) = self.inventories.campfires.remove(&key) else {
                continue;
            };
            let (world, pos) = (&key.0, key.1);
            // The block is gone or was replaced, or its chunk is gone: what was written
            // stays.
            let written = self
                .chunks
                .get(world)
                .is_some_and(|c| c.block_entity(pos).is_some());
            if !written || !matches!(self.container_at(world, pos), Some((Kind::Campfire, _))) {
                continue;
            }
            if self.cook(&mut data, self.is_lit(world, pos)) {
                self.show_block_entity(world, pos);
                self.wake_campfire(world, pos, data);
                continue;
            }
            if self.tick.is_multiple_of(WRITE_EVERY) {
                self.write_container(world, pos, Kind::Campfire, &data);
            }
            self.inventories.campfires.insert(key, data);
        }
    }

    /// One tick of the food of one campfire. Returns whether an item changed.
    fn cook(&self, data: &mut ContainerData, lit: bool) -> bool {
        let items = &self.inventories.data;
        let mut changed = false;
        for (place, stack) in &mut data.items {
            let Some(slot) = data.campfire.get_mut(usize::from(*place)) else {
                continue;
            };
            if slot.total == 0 {
                continue;
            }
            if !lit {
                slot.cooked = slot.cooked.saturating_sub(2);
                continue;
            }
            slot.cooked = slot.cooked.saturating_add(1);
            if slot.cooked < slot.total {
                continue;
            }
            *slot = CookingSlot::default();
            let key = (CookingKind::Campfire, stack.kind.id);
            let made = items
                .recipes
                .cooking
                .get(&key)
                .and_then(|r| ItemStack::new(items.table.by_id(r.result)?, 1));
            if let Some(made) = made {
                *stack = made;
                changed = true;
            }
        }
        changed
    }
}
