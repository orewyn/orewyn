//! What harms a boat and what a broken one leaves.

use orewyn_shared::world::behaviour::BlockView as _;
use orewyn_shared::world::game_rules::ENTITY_DROPS;

use super::Boat;
use crate::kernel::inventory::Holding;
use crate::kernel::tick::State;
use crate::kernel::vehicle::{Blow, Harm, block_of, chunk_at};
use crate::model::GameMode;
use crate::model::item::{CustomName, ItemStack};

impl State {
    /// Harms the boat `number` of `world`, and removes it if that breaks it.
    pub(crate) fn damage_boat(&mut self, world: &str, number: u64, harm: Harm) {
        let creative = harm
            .by
            .is_some_and(|by| self.mode_of(by) == GameMode::Creative);
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let Some(boat) = chunks.boats.get_mut(number) else {
            return;
        };
        boat.velocity = std::array::from_fn(|a| boat.velocity[a] + harm.push[a]);
        let blow = boat.wobble.hurt(harm.amount, creative);
        let at = chunk_at(boat.position);
        chunks.touch(at);
        match blow {
            Blow::Stays => {}
            Blow::Discarded => self.remove_boat(world, number, false),
            Blow::Destroyed => self.remove_boat(world, number, true),
        }
    }

    /// Takes a broken boat away. What its chest held drops, and with `item` the boat itself,
    /// unless the world drops nothing from entities.
    fn remove_boat(&mut self, world: &str, number: u64, item: bool) {
        let drops = self
            .chunks
            .get(world)
            .is_some_and(|c| c.game_rules().bool(ENTITY_DROPS));
        if drops {
            self.unpack_vehicle_loot(world, Holding::Boat(number), None);
        }
        // While the boat is still there to say where the lead falls.
        let tied = self.tracking.boat_id(world, number);
        let tied = tied.filter(|_| drops && self.boat_leashed(world, number));
        if let Some(id) = tied {
            self.drop_lead(id);
        }
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let Some(boat) = chunks.boats.take(number) else {
            return;
        };
        chunks.touch(chunk_at(boat.position));
        if drops {
            self.spill_boat(world, &boat, item);
        }
    }

    fn boat_leashed(&self, world: &str, number: u64) -> bool {
        let boat = self.chunks.get(world).and_then(|c| c.boats.get(number));
        boat.is_some_and(|b| b.leash.is_some())
    }

    // ponytail: whole stacks, where vanilla splits them into heaps of 10 to 30.
    fn spill_boat(&mut self, world: &str, boat: &Boat, item: bool) {
        let at = block_of(boat.position);
        let mut stacks: Vec<ItemStack> = if boat.kind.has_chest() {
            let held = boat.contents(&self.inventories.data).items;
            held.into_iter().map(|(_, stack)| stack).collect()
        } else {
            Vec::new()
        };
        let kind = self.inventories.data.table.get(boat.kind.id());
        let mut own = kind.filter(|_| item).and_then(|k| ItemStack::new(k, 1));
        if let Some(name) = CustomName::of_entity(&boat.nbt) {
            own = own.map(|stack| stack.with_custom_name(&name));
        }
        if let Some(own) = &own {
            self.made_flow(own, crate::kernel::item_flow::Cause::Loot);
        }
        stacks.extend(own);
        for stack in stacks {
            self.drop_from_block(world, at, stack);
        }
    }
}
