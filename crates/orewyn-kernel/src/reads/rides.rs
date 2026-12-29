//! What plugins read of who rides what
//! ([ADR-2524](../../../../docs/adr/ADR-2524-plugins-read-who-rides-what.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use uuid::Uuid;

use crate::kernel::boat::Boats;
use crate::kernel::minecart::Carts;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::worlds::Seating;

/// What was published, and who must be looked at again.
#[derive(Debug, Default)]
pub(super) struct Rides {
    primed: bool,
    /// The UUID under which each one is published, to find it once it is gone.
    published: BTreeMap<EntityId, Uuid>,
    /// The players and those on the seats at the last publish: a seat changes without its
    /// entity changing.
    watched: BTreeSet<EntityId>,
}

impl State {
    pub(super) fn publish_seatings(&mut self, changed: &[EntityId]) {
        if !self.worlds.wants_seatings() {
            return;
        }
        let worlds = Arc::clone(&self.worlds);
        let mut rides = std::mem::take(&mut self.reads.rides);
        let all = (!rides.primed).then(|| self.all_entities());
        rides.primed = true;
        let players: BTreeMap<EntityId, Uuid> =
            self.players.iter().map(|(&uuid, &id)| (id, uuid)).collect();
        let seats = &self.entities.riding;
        let mut watched: BTreeSet<EntityId> = players.keys().copied().collect();
        watched.extend(seats.vehicles().flat_map(|v| seats.riders(v)).copied());
        watched.extend(seats.vehicles());
        let mut due = std::mem::replace(&mut rides.watched, watched);
        due.extend(&rides.watched);
        due.extend(all.as_deref().unwrap_or(changed));
        worlds.update_seatings(|held| {
            // All that was published goes first: a new entity may have the UUID of an old one.
            let mut now = Vec::new();
            for &id in &due {
                let seating = self.seating(id, &players);
                let old = rides.published.get(&id).copied();
                match seating {
                    Some((uuid, seating)) => now.push((id, uuid, seating)),
                    None => {
                        rides.published.remove(&id);
                    }
                }
                if let Some(old) = old
                    && now.last().is_none_or(|n| n.0 != id || n.1 != old)
                {
                    held.remove(&old);
                }
            }
            for (id, uuid, seating) in now {
                rides.published.insert(id, uuid);
                if held.get(&uuid).is_none_or(|held| **held != seating) {
                    held.insert(uuid, Arc::new(seating));
                }
            }
        });
        self.reads.rides = rides;
    }

    /// The UUID and the seating of an entity or a player; a vehicle that is neither has none.
    fn seating(&self, id: EntityId, players: &BTreeMap<EntityId, Uuid>) -> Option<(Uuid, Seating)> {
        let entity = self.entities.all.get(&id);
        let (uuid, world) = match entity {
            Some(e) => (e.uuid, e.world()),
            None => (*players.get(&id)?, self.members.get(&id)?),
        };
        // A mob carries entities; players and entities also sit on seats.
        let carried = entity.map_or(&[][..], |e| e.riders.as_slice());
        let seated = self.entities.riding.riders(id).iter();
        let riders = carried
            .iter()
            .chain(seated.filter(|r| !carried.contains(r)))
            .filter_map(|&r| self.rider_uuid(r, players))
            .collect();
        let vehicle = self.entities.riding.vehicle_of(id);
        let vehicle = vehicle.or_else(|| entity.and_then(|e| e.vehicle));
        let seating = Seating {
            world: world.clone(),
            vehicle: vehicle.and_then(|v| self.vehicle_uuid(v, players)),
            riders,
        };
        Some((uuid, seating))
    }

    fn rider_uuid(&self, id: EntityId, players: &BTreeMap<EntityId, Uuid>) -> Option<Uuid> {
        let entity = self.entities.all.get(&id).map(|e| e.uuid);
        entity.or_else(|| players.get(&id).copied())
    }

    /// As `rider_uuid`, and a boat or a minecart, which are no entities of the table.
    fn vehicle_uuid(&self, id: EntityId, players: &BTreeMap<EntityId, Uuid>) -> Option<Uuid> {
        let boat = || self.tracking.boat_world(id);
        let cart = || self.tracking.cart_world(id);
        self.rider_uuid(id, players)
            .or_else(|| boat().map(|(world, number)| Boats::uuid(&world, number)))
            .or_else(|| cart().map(|(world, number)| Carts::uuid(&world, number)))
    }
}
