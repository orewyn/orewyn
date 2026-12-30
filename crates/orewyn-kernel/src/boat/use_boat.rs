//! What a player does to a boat: getting in, opening its chest and breaking it.

use orewyn_shared::world::physics::Aabb;

use super::{Boats, HEIGHT, WIDTH};
use crate::kernel::inventory::Holding;
use crate::kernel::riding::Hull;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Harm;
use crate::model::{AppearanceFormat, GameMode, Text};

impl State {
    /// The boat that clients know as `target`, in the player's world.
    pub(crate) fn boat_of(&self, player: EntityId, target: u64) -> Option<(String, u64)> {
        let world = self.members.get(&player)?;
        let number = self.tracking.boat_number(world, target)?;
        Some((world.clone(), number))
    }

    /// The custom name of the boat `number` of `world`, if it has one.
    pub(crate) fn boat_name(&self, world: &str, number: u64) -> Option<Text> {
        let format = self.player_settings.items.format.as_deref();
        let format = format.map(|f| -> &dyn AppearanceFormat { f });
        self.chunks
            .get(world)?
            .boats
            .get(number)?
            .shown_name(format)
    }

    /// The box of the boat, if the player stands in its world.
    fn boat_box(&self, player: EntityId, world: &str, number: u64) -> Option<Aabb> {
        let same = self.members.get(&player).is_some_and(|w| w == world);
        let boat = self.chunks.get(world)?.boats.get(number)?;
        same.then(|| Aabb::of_entity(boat.position.into(), WIDTH, HEIGHT))
    }

    /// Whether the player is near enough to the boat to keep its screen open.
    pub(crate) fn boat_screen_reaches(&self, player: EntityId, world: &str, number: u64) -> bool {
        self.boat_box(player, world, number)
            .is_some_and(|hit| self.screen_reaches(player, hit))
    }

    /// A player uses a boat: they get in, or open its chest when they sneak or no seat is
    /// free. Returns whether `target` is a boat.
    pub(crate) fn use_boat(&mut self, player: EntityId, target: u64) -> bool {
        let Some((world, number)) = self.boat_of(player, target) else {
            return false;
        };
        if self.mode_of(player) == GameMode::Spectator
            || !self
                .boat_box(player, &world, number)
                .is_some_and(|hit| self.use_reaches(player, hit))
        {
            return true;
        }
        let Some(boat) = self.chunks.get(&world).and_then(|c| c.boats.get(number)) else {
            return true;
        };
        let (kind, position, under) = (boat.kind, boat.position, boat.is_under_water());
        let sneaking = self.body(player).stance.sneaking;
        let vehicle = EntityId(target);
        let hull = Hull {
            position,
            width: WIDTH,
            height: HEIGHT,
        };
        let riding = &self.entities.riding;
        let free =
            riding.vehicle_of(player).is_none() && riding.riders(vehicle).len() < kind.seats();
        if !sneaking && !under && free {
            // Named first, for the report of the mount.
            let uuid = Boats::uuid(&world, number);
            let id = kind.id().trim_start_matches("minecraft:");
            self.entities.riding.named(vehicle, id, uuid);
            self.sit_on(player, vehicle, hull, kind.seats());
        } else if kind.has_chest() {
            self.open_vehicle(player, Holding::Boat(number));
        }
        true
    }

    /// The inventory key of a rider: the screen of its mount or the chest of its boat opens.
    pub(crate) fn open_vehicle_inventory(&mut self, player: EntityId) {
        let vehicle = self.entities.riding.vehicle_of(player);
        if vehicle.is_some_and(|mob| self.open_mount_screen(player, mob)) {
            return;
        }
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
            || !self
                .boat_box(player, &world, number)
                .is_some_and(|hit| self.attack_reaches(player, hit))
        {
            return true;
        }
        self.damage_boat(&world, number, Harm::hit(amount, Some(player)));
        true
    }
}
