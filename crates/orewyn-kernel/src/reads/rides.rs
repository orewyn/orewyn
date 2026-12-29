//! What plugins read of who rides what
//! ([ADR-2524](../../../../docs/adr/ADR-2524-plugins-read-who-rides-what.md)).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use uuid::Uuid;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::tracking::chunked::Chunked;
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
    /// The chunked entities of the last publish, to drop those that are gone.
    chunked: BTreeSet<EntityId>,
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
        // `ponytail:` every chunked entity is read again each tick while a plugin reads
        // seatings. Upgrade path: note which chunked entities changed.
        let chunked: BTreeMap<EntityId, Chunked> = self.all_chunked().into_iter().collect();
        due.extend(std::mem::replace(
            &mut rides.chunked,
            chunked.keys().copied().collect(),
        ));
        due.extend(&rides.chunked);
        worlds.update_seatings(|held| {
            // All that was published goes first: a new entity may have the UUID of an old one.
            let mut now = Vec::new();
            for &id in &due {
                let seating = self.seating(id, &players, &chunked);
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

    /// The UUID and the seating of a player or an entity, chunked or not.
    fn seating(
        &self,
        id: EntityId,
        players: &BTreeMap<EntityId, Uuid>,
        chunked: &BTreeMap<EntityId, Chunked>,
    ) -> Option<(Uuid, Seating)> {
        let entity = self.entities.all.get(&id);
        let (uuid, world) = match (entity, chunked.get(&id)) {
            (Some(e), _) => (e.uuid, e.world()),
            (None, Some(c)) => (c.uuid, &c.world),
            (None, None) => (*players.get(&id)?, self.members.get(&id)?),
        };
        // A mob carries entities; players and entities also sit on seats.
        let carried = entity.map_or(&[][..], |e| e.riders.as_slice());
        let seated = self.entities.riding.riders(id).iter();
        let riders = carried
            .iter()
            .chain(seated.filter(|r| !carried.contains(r)))
            .filter_map(|&r| self.uuid_on_seat(r, players, chunked))
            .collect();
        let vehicle = self.entities.riding.vehicle_of(id);
        let vehicle = vehicle.or_else(|| entity.and_then(|e| e.vehicle));
        let seating = Seating {
            world: world.clone(),
            vehicle: vehicle.and_then(|v| self.uuid_on_seat(v, players, chunked)),
            riders,
        };
        Some((uuid, seating))
    }

    fn uuid_on_seat(
        &self,
        id: EntityId,
        players: &BTreeMap<EntityId, Uuid>,
        chunked: &BTreeMap<EntityId, Chunked>,
    ) -> Option<Uuid> {
        let entity = self.entities.all.get(&id).map(|e| e.uuid);
        let player = || players.get(&id).copied();
        entity
            .or_else(player)
            .or_else(|| chunked.get(&id).map(|c| c.uuid))
    }
}
