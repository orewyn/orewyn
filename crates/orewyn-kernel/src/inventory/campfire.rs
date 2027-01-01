//! Campfires: food goes on by hand and cooks while the fire is lit, and drops when it is done,
//! ticked as in vanilla. A plugin that claims the block with `smelt` decides what it takes.

use crate::kernel::item_flow::Cause;
use crate::model::item::{ContainerData, Cooking, CookingKind, CookingSlot, ItemStack};
use orewyn_shared::world::behaviour::Pos;

use super::claimed::{Failed, RETRY_TICKS};
use super::container::Kind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use orewyn_contracts::BlockHook;

/// Ticks between two writes of the progress into the block entity.
const WRITE_EVERY: u64 = 20;
/// [`RETRY_TICKS`] as the time of a place of a campfire.
#[expect(clippy::cast_possible_truncation, reason = "a few seconds")]
const RETRY: u16 = RETRY_TICKS as u16;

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
        let held = self.inventory(player).hotbar(hotbar).cloned();
        held.is_some_and(|held| self.put_food(player, &world, pos, hotbar, &held))
    }

    fn put_food(
        &mut self,
        player: EntityId,
        world: &str,
        pos: Pos,
        hotbar: u8,
        held: &ItemStack,
    ) -> bool {
        // A claimant whose call failed takes nothing.
        let Ok(Some(Cooking { time, .. })) = self.campfire_cooking(world, pos, held) else {
            return false;
        };
        // The plugin that was asked may have changed the block.
        if !matches!(self.container_at(world, pos), Some((Kind::Campfire, _))) {
            return true;
        }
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
        self.interacted(player, "interact_with_campfire");
        self.wake_campfire(world, pos, data);
        self.show_block_entity(world, pos);
        true
    }

    /// What the food cooks into: the answer of the plugin that claims the block, or else
    /// the recipe.
    fn campfire_cooking(
        &mut self,
        world: &str,
        pos: Pos,
        food: &ItemStack,
    ) -> Result<Option<Cooking>, Failed> {
        if let Some(owner) = self.station(world, pos, BlockHook::Smelt) {
            return self.claimed_cooking(world, pos, owner, CookingKind::Campfire, food);
        }
        let key = (CookingKind::Campfire, food.kind.id);
        Ok(self.inventories.data.recipes.cooking.get(&key).cloned())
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

    /// Takes up a campfire that was written from outside: each place with food and no time
    /// gets the time of what takes it, and the viewers see the food.
    pub(super) fn start_campfire(&mut self, world: &str, pos: Pos, data: &ContainerData) {
        let key = (world.to_owned(), pos);
        self.inventories.campfires.remove(&key);
        self.write_container(world, pos, Kind::Campfire, data);
        let mut times = Vec::new();
        for (place, slot) in (0_u8..).zip(data.campfire) {
            let food = at(data, usize::from(place)).filter(|_| slot.total == 0);
            let Some(food) = food else {
                continue;
            };
            // A claimant whose call failed is asked again when the time is up.
            let made = self.campfire_cooking(world, pos, food);
            times.push((place, made.map_or(RETRY, |m| m.map_or(0, |c| c.time))));
        }
        // The plugin that was asked may have changed the block.
        if !matches!(self.container_at(world, pos), Some((Kind::Campfire, _))) {
            return;
        }
        let mut data = self.read_container(world, pos);
        for (place, total) in times {
            if let Some(slot) = data.campfire.get_mut(usize::from(place)) {
                slot.total = total;
            }
        }
        self.wake_campfire(world, pos, data);
        self.show_block_entity(world, pos);
    }

    /// Sends the block entity again to the clients that see the block.
    pub(super) fn show_block_entity(&mut self, world: &str, pos: Pos) {
        let entities = self.blocks.entities.entry(world.to_owned()).or_default();
        entities.insert(pos);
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
            if !self.holds_entity(world, pos, Kind::Campfire) {
                continue;
            }
            let due = cook(&mut data, self.property(world, pos, "lit") == Some("true"));
            if !due.is_empty() {
                let done = self.finish_food(world, pos, &mut data, &due);
                // A plugin that was asked may have changed the block.
                if !self.holds_entity(world, pos, Kind::Campfire) {
                    continue;
                }
                for stack in done {
                    self.making(Cause::Smelted, |st| st.drop_from_block(world, pos, stack));
                }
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

    /// Takes the food of the places `due` off the fire and returns what it became. Food
    /// stays on if the claimant cannot be asked, and it is asked again.
    fn finish_food(
        &mut self,
        world: &str,
        pos: Pos,
        data: &mut ContainerData,
        due: &[u8],
    ) -> Vec<ItemStack> {
        let mut done = Vec::new();
        for &place in due {
            let Some(food) = at(data, usize::from(place)).cloned() else {
                continue;
            };
            let made = self.campfire_cooking(world, pos, &food);
            let Some(slot) = data.campfire.get_mut(usize::from(place)) else {
                continue;
            };
            let Ok(made) = made else {
                slot.total = slot.cooked.saturating_add(RETRY);
                continue;
            };
            *slot = CookingSlot::default();
            data.items.retain(|i| i.0 != place);
            // Food that nothing takes any more drops as it is.
            done.push(made.map_or(food, |m| m.result));
        }
        done
    }

    /// Lights the campfire at `pos` that a burning arrow hit, unless water is in it.
    pub(crate) fn light_campfire(&mut self, world: &str, pos: Pos) {
        let dry = self.property(world, pos, "waterlogged") == Some("false");
        let unlit = self.property(world, pos, "lit") == Some("false");
        if dry && unlit && matches!(self.container_at(world, pos), Some((Kind::Campfire, _))) {
            self.set_property(world, pos, "lit", "true");
        }
    }
}

/// One tick of the food of one campfire. Returns the places whose food is done.
fn cook(data: &mut ContainerData, lit: bool) -> Vec<u8> {
    let mut due = Vec::new();
    for (place, _) in &data.items {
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
        if slot.cooked >= slot.total {
            due.push(*place);
        }
    }
    due
}
