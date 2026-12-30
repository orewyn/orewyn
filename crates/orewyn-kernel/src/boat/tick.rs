//! One tick of the boats: the wobble fades, those that no player steers float, the blocks
//! and those around act on them, and riders go along.

use super::float::Sea;
use super::{Boat, HEIGHT, WIDTH};
use crate::kernel::riding::Hull;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::chunk_at;
use crate::model::DismountReason;
use orewyn_shared::world::SavedLeash;

/// Ticks under water until a boat throws its riders off.
const DROWNS_AFTER: u32 = 60;
/// Where a rider's feet are below its seat.
const SEAT_DROP: f64 = 0.6;

impl State {
    pub(crate) fn tick_boats(&mut self) {
        let worlds: Vec<String> = self.chunks.keys().cloned().collect();
        for world in worlds {
            self.tick_boats_of(&world);
        }
        self.drop_stranded_riders();
    }

    fn tick_boats_of(&mut self, world: &str) {
        let numbers: Vec<(u64, Option<EntityId>)> = match self.chunks.get(world) {
            Some(c) => c
                .boats
                .iter()
                .map(|(n, _)| (n, self.tracking.boat_id(world, n)))
                .collect(),
            None => return,
        };
        let physics = self
            .chunks
            .get(world)
            .and_then(|c| c.providers.physics.clone());
        for (number, id) in numbers {
            let riders = id.map_or_else(Vec::new, |id| self.entities.riding.riders(id).to_vec());
            // In a frozen game only a boat that a player steers moves, as in vanilla.
            let steered = riders.first().is_some_and(|r| self.members.contains_key(r));
            if self.tick_seated_boat(world, number, id) {
                continue;
            }
            if self.ticking.stands() && !steered {
                continue;
            }
            let Some(chunks) = self.chunks.get_mut(world) else {
                return;
            };
            let Some(mut boat) = chunks.boats.take(number) else {
                continue;
            };
            let before = boat.saved_bits();
            let from = chunk_at(boat.position);
            boat.wobble.changed = false;
            boat.wobble.calm();
            // Only a player's client moves it.
            if !steered {
                boat.paddle([false; 2]);
            }
            if let Some(physics) = &physics {
                let sea = Sea {
                    chunks,
                    physics: &**physics,
                };
                sea.feel(&mut boat);
                boat.drowned = if boat.is_under_water() {
                    boat.drowned.saturating_add(1)
                } else {
                    0
                };
                if !steered {
                    sea.drift(&mut boat);
                }
            }
            boat.start = boat.position;
            let (position, drowned) = (boat.position, boat.drowned);
            if boat.saved_bits() != before {
                chunks.touch(from);
                chunks.touch(chunk_at(position));
            }
            chunks.boats.put(number, boat);
            self.feel_blocks(world, number, steered);
            let Some(id) = id else {
                continue;
            };
            self.crowd_boat(world, number, id);
            self.tie_boat(world, number, id);
            self.seat_riders(world, number, id, drowned);
        }
    }

    /// A boat that sits on something only takes its riders along. Returns whether it does.
    fn tick_seated_boat(&mut self, world: &str, number: u64, id: Option<EntityId>) -> bool {
        let held = self
            .chunks
            .get(world)
            .is_some_and(|c| c.boats.held.contains(&number));
        if let Some(id) = id.filter(|_| held) {
            self.seat_riders(world, number, id, 0);
        }
        held
    }

    /// Moors the boat and takes its riders along, or throws them off once it has drowned.
    fn seat_riders(&mut self, world: &str, number: u64, id: EntityId, drowned: u32) {
        let riders = self.entities.riding.riders(id).to_vec();
        let Some(boat) = self.chunks.get(world).and_then(|c| c.boats.get(number)) else {
            return;
        };
        let (kind, position, yaw) = (boat.kind, boat.position, boat.yaw);
        if riders.is_empty() {
            return;
        }
        let hull = Hull {
            position,
            width: WIDTH,
            height: HEIGHT,
        };
        self.entities.riding.moored(id, hull);
        for (seat, &rider) in riders.iter().enumerate() {
            if drowned >= DROWNS_AFTER {
                self.get_off(rider, DismountReason::Submerged);
            } else {
                let mob = !self.members.contains_key(&rider);
                let seat = seat_of(kind, position, yaw, seat, riders.len(), mob);
                self.carry(rider, seat);
            }
        }
    }

    /// Ties a boat that was saved tied to a fence to a knot there again, or waits for the mob
    /// that held it.
    fn tie_boat(&mut self, world: &str, number: u64, id: EntityId) {
        let boat = self.chunks.get(world).and_then(|c| c.boats.get(number));
        match boat.filter(|b| b.leash.is_none()).and_then(|b| b.tied) {
            Some(SavedLeash::Fence(fence)) => self.tie_again(world, id, fence.into()),
            Some(SavedLeash::Entity(holder)) => self.await_holder(id, holder),
            None => {}
        }
    }

    /// Riders whose vehicle is gone, or who are no longer able to sit in it.
    fn drop_stranded_riders(&mut self) {
        let mut gone = Vec::new();
        for vehicle in self.entities.riding.vehicles() {
            // Entities and players look after their own riders.
            if self.entities.all.contains_key(&vehicle) || self.members.contains_key(&vehicle) {
                continue;
            }
            let found = self.chunked(vehicle).map(|c| c.world);
            for &rider in self.entities.riding.riders(vehicle) {
                let sits = found.as_ref();
                if !sits.is_some_and(|w| self.still_sits(rider, vehicle, w)) {
                    gone.push(rider);
                }
            }
        }
        for rider in gone {
            self.strand(rider);
        }
    }
}

/// Where the feet of the rider in `seat` of `aboard` riders are.
fn seat_of(
    kind: orewyn_shared::world::BoatKind,
    [x, y, z]: [f64; 3],
    yaw: f32,
    seat: usize,
    aboard: usize,
    mob: bool,
) -> [f64; 3] {
    let lift = if kind.is_raft() {
        HEIGHT * f64::from(0.888_888_9_f32)
    } else {
        HEIGHT / 3.0
    };
    // ponytail: every mob sits a little ahead, as animals do in a shared boat, and none is
    // lowered by the height of its own seat.
    let ahead = if mob && aboard > 1 { 0.2 } else { 0.0 };
    let drop = if mob { 0.0 } else { SEAT_DROP };
    let along = ahead
        + f64::from(match (aboard, seat) {
            (2.., 0) => 0.2_f32,
            (2.., _) => -0.6,
            _ if kind.has_chest() => 0.15,
            _ => 0.0,
        });
    let yaw = f64::from(yaw).to_radians();
    [
        x - along * yaw.sin(),
        y + lift - drop,
        z + along * yaw.cos(),
    ]
}

impl Boat {
    /// Sets the paddles that clients show.
    pub(super) fn paddle(&mut self, paddles: [bool; 2]) {
        if self.paddles != paddles {
            self.paddles = paddles;
            self.paddled = true;
        }
    }
}
