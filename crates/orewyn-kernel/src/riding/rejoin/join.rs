//! Puts the vehicle of a player who joins back into its world, and the player back on it.

use orewyn_shared::world::ChunkPos;
use uuid::Uuid;

use crate::kernel::chunks::chunk_of;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::Fleet;
use crate::model::SavedPlayer;
use crate::model::item::SavedVehicle;

impl State {
    /// Brings back the vehicle that left with `player`. One that cannot come back stays in
    /// the player's file.
    pub(crate) fn join_vehicle(&mut self, player: EntityId, saved: &SavedPlayer) {
        let Some(kept) = saved.root_vehicle.as_deref() else {
            return;
        };
        let there = self.members.get(&player).filter(|w| **w == saved.dimension);
        let format = self.inventories.data.format.as_ref();
        let read = format.and_then(|f| f.unstow_vehicle(&kept.entity));
        let spawned = there
            .cloned()
            .zip(read)
            .and_then(|(world, (vehicle, uuid))| {
                let root = self.spawn_vehicle(&world, vehicle, Uuid::from_bytes(uuid))?;
                Some((uuid, root))
            });
        let Some((root, root_now)) = spawned else {
            let unspawned = &mut self.entities.riding.unspawned;
            unspawned.insert(player, kept.clone());
            return;
        };
        let target = if kept.attach == root {
            root_now
        } else {
            Uuid::from_bytes(kept.attach)
        };
        self.mount_any(player, target);
        // As vanilla, a player who gets on sits ahead of the mobs.
        self.entities.riding.lead(player);
    }

    /// Adds the vehicle to `world`, unless it is there already. Returns the UUID that it
    /// has now.
    fn spawn_vehicle(&mut self, world: &str, vehicle: SavedVehicle, uuid: Uuid) -> Option<Uuid> {
        let at = match &vehicle {
            SavedVehicle::Boat(b) => <[f64; 3]>::from(b.position),
            SavedVehicle::Cart(c) => c.position.into(),
            SavedVehicle::Entity(e) => e.position.into(),
        };
        let pos = at
            .iter()
            .all(|v| v.is_finite())
            .then(|| chunk_of(at[0], at[2]))?;
        let chunks = self.chunks.get_mut(world)?;
        chunks.load_at_once(&self.pool, pos);
        chunks.full(pos)?;
        self.take_up_entities(world);
        match vehicle {
            SavedVehicle::Boat(boat) => {
                let chunks = self.chunks.get_mut(world)?;
                let number = chunks.boats.add_saved(&boat);
                self.tracking.number_boat(world, number, &mut self.store);
                self.board_added(world, pos);
                Some(Fleet::<crate::kernel::boat::Boat>::uuid(world, number))
            }
            SavedVehicle::Cart(cart) => {
                let chunks = self.chunks.get_mut(world)?;
                let number = chunks.carts.add_saved(&cart);
                self.tracking.number_cart(world, number, &mut self.store);
                self.board_added(world, pos);
                Some(Fleet::<crate::kernel::minecart::Cart>::uuid(world, number))
            }
            // A chunk that was saved before a crash may hold it still.
            SavedVehicle::Entity(_) if self.entities.find(uuid).is_some() => Some(uuid),
            SavedVehicle::Entity(entity) => {
                let id = self.revive_entity(world, None, *entity).ok()?;
                Some(self.entities.all.get(&id)?.uuid)
            }
        }
    }

    fn board_added(&mut self, world: &str, pos: ChunkPos) {
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.arrived.boarding.insert(pos);
            chunks.touch(pos);
        }
        self.board_vehicles(world);
    }
}
