//! The vehicle of a player who leaves while riding goes with the player's file and comes back
//! when the player joins, as vanilla's `RootVehicle`
//! ([ADR-3938](../../../../docs/adr/ADR-3938-a-vehicle-leaves-with-its-only-player.md)).

use std::collections::BTreeSet;

use orewyn_shared::world::SavedEntity;
use uuid::Uuid;

mod join;

use crate::kernel::entities::saving::is_mob_kind;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::{Vehicle, chunk_at};
use crate::model::RootVehicle;
use crate::model::item::SavedVehicle;

impl super::Riding {
    pub(crate) fn forget_unspawned(&mut self, player: EntityId) {
        self.unspawned.remove(&player);
    }
}

impl State {
    /// The vehicle at the bottom of what `rider` sits on.
    fn root_of(&self, rider: EntityId) -> Option<EntityId> {
        let under = |id: EntityId| {
            let entity = || self.entities.all.get(&id).and_then(|e| e.vehicle);
            self.entities.riding.vehicle_of(id).or_else(entity)
        };
        std::iter::successors(under(rider), |&id| under(id)).last()
    }

    /// The vehicle that leaves with `player`: a boat, a minecart or a mob that carries no
    /// other player, as in vanilla. One of a plugin stays.
    fn leaves_with(&self, player: EntityId) -> Option<EntityId> {
        self.player_settings.store.as_ref()?;
        let root = self.root_of(player)?;
        let aboard = self.entities.riding.vehicles();
        let mut players = aboard
            .flat_map(|v| self.entities.riding.riders(v))
            .filter(|&&r| self.members.contains_key(&r) && self.root_of(r) == Some(root));
        let alone = players.next().is_some() && players.next().is_none();
        let own = self.entities.all.get(&root);
        let free = match own {
            // Only a mob is a vehicle in vanilla: anything else that is sat on stays.
            Some(e) => e.owner.is_none() && is_mob_kind(e.kind) && self.is_saved(root),
            None => {
                self.tracking.boat_world(root).is_some() || self.tracking.cart_world(root).is_some()
            }
        };
        (alone && free).then_some(root)
    }

    /// The vehicles of `world` that a player file keeps instead of a chunk. Each of those
    /// players is saved now, so that no save of the chunks loses a vehicle.
    pub(crate) fn save_carried(&mut self, world: &str) -> BTreeSet<EntityId> {
        let riders: Vec<(Uuid, EntityId)> = self
            .players
            .iter()
            .filter(|(_, p)| self.members.get(p).is_some_and(|w| w == world))
            .filter_map(|(&uuid, &p)| Some((uuid, self.leaves_with(p)?)))
            .collect();
        for &(uuid, _) in &riders {
            self.save_uuid(uuid);
        }
        riders.into_iter().map(|(_, root)| root).collect()
    }

    /// What the file of `player` keeps of its vehicle.
    pub(crate) fn root_vehicle(&self, player: EntityId) -> Option<RootVehicle> {
        let kept = self.entities.riding.unspawned.get(&player);
        let Some(root) = self.leaves_with(player) else {
            return kept.cloned();
        };
        let (vehicle, fallback) = self.vehicle_now(root)?;
        let format = self.inventories.data.format.as_ref()?;
        let (entity, uuid) = format.stow_vehicle(&vehicle, fallback.into_bytes())?;
        let direct = self.entities.riding.vehicle_of(player)?;
        let attach = match self.entities.all.get(&direct) {
            Some(e) if direct != root => e.uuid.into_bytes(),
            _ => uuid,
        };
        Some(RootVehicle { attach, entity })
    }

    /// A vehicle and its riders as they are now, and the UUID that clients know it by.
    fn vehicle_now(&self, root: EntityId) -> Option<(SavedVehicle, Uuid)> {
        if let Some(e) = self.entities.all.get(&root) {
            let record = self.record(root)?;
            return Some((SavedVehicle::Entity(Box::new(record)), e.uuid));
        }
        let uuid = self.chunked(root)?.uuid;
        let riders: Vec<SavedEntity> = self.riders_of(Some(root));
        if let Some((world, n)) = self.tracking.boat_world(root) {
            let mut saved = self.chunks.get(&world)?.boats.get(n)?.saved();
            saved.riders = riders;
            return Some((SavedVehicle::Boat(Box::new(saved)), uuid));
        }
        let (world, n) = self.tracking.cart_world(root)?;
        let mut saved = self.chunks.get(&world)?.carts.get(n)?.saved();
        saved.riders = riders;
        Some((SavedVehicle::Cart(Box::new(saved)), uuid))
    }

    /// Saves a player who leaves, and takes the vehicle that its file now keeps out of the
    /// world, so that it is there once.
    pub(crate) fn save_leaving(&mut self, uuid: Uuid) {
        self.save_uuid(uuid);
        let Some(&player) = self.players.get(&uuid) else {
            return;
        };
        let Some(root) = self.leaves_with(player) else {
            return;
        };
        // Its leaving is all that plugins hear of it.
        self.entities.riding.dismount(player);
        if self.entities.all.contains_key(&root) {
            return self.unload_with_riders(root);
        }
        for rider in self.entities.riding.riders(root).to_vec() {
            self.entities.riding.dismount(rider);
            self.unload_with_riders(rider);
        }
        if let Some((world, n)) = self.tracking.boat_world(root) {
            if let Some(chunks) = self.chunks.get_mut(&world)
                && let Some(boat) = chunks.boats.take(n)
            {
                chunks.touch(chunk_at(boat.position()));
            }
        } else if let Some((world, n)) = self.tracking.cart_world(root)
            && let Some(chunks) = self.chunks.get_mut(&world)
            && let Some(cart) = chunks.carts.take(n)
        {
            chunks.touch(chunk_at(cart.position()));
        }
    }
}
