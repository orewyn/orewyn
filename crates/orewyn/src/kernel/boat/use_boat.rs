//! What a player does to a boat: getting in, opening its chest and breaking it.

use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::game_rules::ENTITY_DROPS;

use super::{Boat, HEIGHT, WIDTH};
use crate::kernel::inventory::Holding;
use crate::kernel::riding::Hull;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::{Blow, block_of, chunk_at};
use crate::model::GameMode;
use crate::model::item::ItemStack;

impl State {
    /// The boat that clients know as `target`, in the player's world.
    pub(crate) fn boat_of(&self, player: EntityId, target: u64) -> Option<(String, u64)> {
        let world = self.members.get(&player)?;
        let number = self.tracking.boat_number(world, target)?;
        Some((world.clone(), number))
    }

    pub(crate) fn boat_in_reach(&self, player: EntityId, world: &str, number: u64) -> bool {
        let same = self.members.get(&player).is_some_and(|w| w == world);
        let boat = self.chunks.get(world).and_then(|c| c.boats.get(number));
        same && boat.is_some_and(|b| self.reaches_box(player, b.position, WIDTH, HEIGHT))
    }

    /// A player uses a boat: they get in, or open its chest when they sneak or no seat is
    /// free. Returns whether `target` is a boat.
    pub(crate) fn use_boat(&mut self, player: EntityId, target: u64) -> bool {
        let Some((world, number)) = self.boat_of(player, target) else {
            return false;
        };
        if self.mode_of(player) == GameMode::Spectator
            || !self.boat_in_reach(player, &world, number)
        {
            return true;
        }
        let Some(boat) = self.chunks.get(&world).and_then(|c| c.boats.get(number)) else {
            return true;
        };
        let (kind, position, under) = (boat.kind, boat.position, boat.is_under_water());
        let sneaking = self.body(player).stance.sneaking;
        let vehicle = EntityId(target);
        if !sneaking && !under && self.entities.riding.mount(player, vehicle, kind.seats()) {
            self.entities.riding.moored(
                vehicle,
                Hull {
                    position,
                    width: WIDTH,
                    height: HEIGHT,
                },
            );
            self.forget_fall(player);
        } else if kind.has_chest() {
            self.open_vehicle(player, Holding::Boat(number));
        }
        true
    }

    /// The inventory key of a rider: the chest of its boat opens.
    pub(crate) fn open_vehicle_inventory(&mut self, player: EntityId) {
        let vehicle = self.entities.riding.vehicle_of(player);
        if let Some((_, number)) = vehicle.and_then(|v| self.tracking.boat_world(v)) {
            self.open_vehicle(player, Holding::Boat(number));
        }
    }

    /// The attack packet on a boat, `since` ticks into the cooldown of the player.
    pub(crate) fn attack_boat(
        &mut self,
        player: EntityId,
        target: u64,
        since: Option<u64>,
    ) -> bool {
        let Some((world, number)) = self.boat_of(player, target) else {
            return false;
        };
        let amount = self.blow_strength(player, since);
        let mode = self.mode_of(player);
        // As vanilla, nobody hits what they sit in.
        if mode == GameMode::Spectator
            || self.entities.riding.vehicle_of(player) == Some(EntityId(target))
            || !self.boat_in_reach(player, &world, number)
        {
            return true;
        }
        let Some(chunks) = self.chunks.get_mut(&world) else {
            return true;
        };
        let Some(boat) = chunks.boats.get_mut(number) else {
            return true;
        };
        let blow = boat.wobble.hurt(amount, mode == GameMode::Creative);
        let at = chunk_at(boat.position);
        chunks.touch(at);
        match blow {
            Blow::Stays => {}
            Blow::Discarded => self.remove_boat(&world, number, false),
            Blow::Destroyed => self.remove_boat(&world, number, true),
        }
        true
    }

    /// Takes a broken boat away. What its chest held drops, and with `item` the boat itself,
    /// unless the world drops nothing from entities.
    fn remove_boat(&mut self, world: &str, number: u64, item: bool) {
        let drops = self
            .chunks
            .get(world)
            .is_some_and(|c| c.game_rules().bool(ENTITY_DROPS));
        if drops {
            self.unpack_vehicle_loot(world, Holding::Boat(number));
        }
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let Some(boat) = chunks.boats.take(number) else {
            return;
        };
        chunks.touch(chunk_at(boat.position));
        if !drops {
            return;
        }
        self.spill_boat(world, &boat, item);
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
        let own = kind.filter(|_| item).and_then(|k| ItemStack::new(k, 1));
        if let Some(own) = &own {
            self.made_flow(own, crate::kernel::item_flow::Cause::Loot);
        }
        stacks.extend(own);
        for stack in stacks {
            self.drop_from_block(world, at, stack);
        }
    }
}
