//! The riders of boats and minecarts, which are saved with their vehicle as vanilla's
//! `Passengers`
//! ([ADR-3719](../../../../../docs/adr/ADR-3719-riders-are-saved-with-their-vehicle.md)).

use std::collections::BTreeSet;

use orewyn_shared::world::{ChunkPos, SavedEntity};

use crate::kernel::riding::Hull;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::{Vehicle, chunk_at};

/// A boat or a minecart of a world.
#[derive(Clone, Copy)]
enum Home {
    Boat(u64),
    Cart(u64),
}

impl State {
    /// Whether an entity sits in a boat or a minecart, which saves it.
    pub(super) fn sits_in_chunk_vehicle(&self, id: EntityId) -> bool {
        let vehicle = self.entities.all.get(&id).and_then(|e| e.vehicle);
        vehicle.is_some_and(|v| {
            self.tracking.boat_world(v).is_some() || self.tracking.cart_world(v).is_some()
        })
    }

    /// Puts the stored riders of the boats and minecarts that loaded into their seats.
    pub(crate) fn board_vehicles(&mut self, world: &str) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        for pos in std::mem::take(&mut chunks.arrived.boarding) {
            let Some(chunks) = self.chunks.get(world) else {
                return;
            };
            let boats = chunks.boats.chunks.get(&pos).into_iter().flatten();
            let carts = chunks.carts.chunks.get(&pos).into_iter().flatten();
            let homes: Vec<Home> = boats
                .map(|&n| Home::Boat(n))
                .chain(carts.map(|&n| Home::Cart(n)))
                .collect();
            for home in homes {
                self.board(world, pos, home);
            }
        }
    }

    fn board(&mut self, world: &str, pos: ChunkPos, home: Home) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let found = match home {
            Home::Boat(n) => chunks.boats.get_mut(n).map(waiting),
            Home::Cart(n) => chunks.carts.get_mut(n).map(waiting),
        };
        let Some((riders, hull)) = found.filter(|(riders, _)| !riders.is_empty()) else {
            return;
        };
        let vehicle = match home {
            Home::Boat(n) => self.tracking.number_boat(world, n, &mut self.store),
            Home::Cart(n) => self.tracking.number_cart(world, n, &mut self.store),
        };
        for rider in riders {
            match self.revive_entity(world, None, rider) {
                Ok(id) => {
                    if self.seat_mob(id, vehicle, usize::MAX) {
                        self.entities.riding.moored(vehicle, hull);
                    }
                }
                // One that the kernel does not run is kept by the chunk, beside the vehicle.
                Err(kept) => {
                    if let (Some(kept), Some(chunks)) = (kept, self.chunks.get_mut(world)) {
                        chunks.add_dormant(pos, *kept);
                    }
                }
            }
        }
    }

    /// Writes down who sits in the boats and minecarts of a world, of all chunks or of
    /// those in `only`, ahead of a save.
    pub(super) fn stow_crews(
        &mut self,
        world: &str,
        only: Option<&[ChunkPos]>,
        carried: &BTreeSet<EntityId>,
    ) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let wanted = |at: [f64; 3]| only.is_none_or(|o| o.contains(&chunk_at(at)));
        let boats = chunks.boats.iter().filter(|(_, b)| wanted(b.position()));
        let carts = chunks.carts.iter().filter(|(_, c)| wanted(c.position()));
        let mut crews: Vec<(Home, Vec<SavedEntity>, bool)> = Vec::new();
        for (n, _) in boats {
            let vehicle = self.tracking.boat_id(world, n);
            let taken = vehicle.is_some_and(|v| carried.contains(&v));
            crews.push((Home::Boat(n), self.riders_of(vehicle), taken));
        }
        for (n, _) in carts {
            let vehicle = self.tracking.cart_id(world, n);
            let taken = vehicle.is_some_and(|v| carried.contains(&v));
            crews.push((Home::Cart(n), self.riders_of(vehicle), taken));
        }
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        for (home, riders, taken) in crews {
            let changed = match home {
                Home::Boat(n) => chunks.boats.get_mut(n).and_then(|b| seat(b, riders, taken)),
                Home::Cart(n) => chunks.carts.get_mut(n).and_then(|c| seat(c, riders, taken)),
            };
            if let Some(at) = changed {
                chunks.touch(at);
            }
        }
    }

    /// The entities in the seats of a vehicle, as a chunk holds them.
    pub(crate) fn riders_of(&self, vehicle: Option<EntityId>) -> Vec<SavedEntity> {
        let riders = vehicle.map_or(&[][..], |v| self.entities.riding.riders(v));
        let saved = riders.iter().filter(|&&r| self.is_saved(r));
        saved.filter_map(|&r| self.record(r)).collect()
    }
}

/// The riders that wait to get into a vehicle, and its box.
fn waiting<V: Vehicle>(vehicle: &mut V) -> (Vec<SavedEntity>, Hull) {
    let [width, height] = V::SIZE;
    let hull = Hull {
        position: vehicle.position(),
        width,
        height,
    };
    (std::mem::take(&mut vehicle.crew().boarding), hull)
}

/// Notes who sits in a vehicle. Returns its chunk if that changed.
fn seat<V: Vehicle>(vehicle: &mut V, riders: Vec<SavedEntity>, carried: bool) -> Option<ChunkPos> {
    let crew = vehicle.crew();
    let changed = crew.seated != riders || crew.carried != carried;
    crew.seated = riders;
    crew.carried = carried;
    changed.then(|| chunk_at(vehicle.position()))
}
