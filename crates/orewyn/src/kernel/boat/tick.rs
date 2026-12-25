//! One tick of the boats: the wobble fades, empty ones float, and riders go along.

use super::float::Sea;
use super::{Boat, HEIGHT, WIDTH};
use crate::kernel::riding::Hull;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::chunk_at;
use crate::model::GameMode;

/// Ticks under water until a boat throws its riders off.
const DROWNS_AFTER: u32 = 60;
/// Where a rider's feet are below its seat (`Player.getVehicleAttachmentPoint`).
const SEAT_DROP: f64 = 0.6;

impl State {
    pub(crate) fn tick_boats(&mut self) {
        let worlds: Vec<String> = self.chunks.keys().cloned().collect();
        for world in worlds {
            self.tick_boats_of(&world);
        }
        self.drop_stranded_riders();
    }

    // complexity: 21, from before the limit (#1446)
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
            if riders.is_empty() {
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
                if riders.is_empty() {
                    sea.drift(&mut boat);
                }
            }
            boat.start = boat.position;
            let (position, yaw, drowned) = (boat.position, boat.yaw, boat.drowned);
            let kind = boat.kind;
            if boat.saved_bits() != before {
                chunks.touch(from);
                chunks.touch(chunk_at(position));
            }
            chunks.boats.put(number, boat);
            let Some(id) = id.filter(|_| !riders.is_empty()) else {
                continue;
            };
            let hull = Hull {
                position,
                width: WIDTH,
                height: HEIGHT,
            };
            self.entities.riding.moored(id, hull);
            for (seat, &rider) in riders.iter().enumerate() {
                if drowned >= DROWNS_AFTER {
                    self.get_off(rider);
                } else {
                    self.carry(rider, seat_of(kind, position, yaw, seat, riders.len()));
                }
            }
        }
    }

    /// Takes a rider along with its vehicle.
    fn carry(&mut self, rider: EntityId, seat: [f64; 3]) {
        if let Some(at) = self.parts.positions.get(&rider).copied() {
            self.set_position(rider, at.moved(Some(seat), None));
        }
    }

    /// Riders whose vehicle is gone, or who are no longer able to sit in it.
    fn drop_stranded_riders(&mut self) {
        let mut gone = Vec::new();
        for vehicle in self.entities.riding.vehicles() {
            let world = self.tracking.boat_world(vehicle);
            let found = world.as_ref().is_some_and(|(w, n)| {
                self.chunks
                    .get(w)
                    .is_some_and(|c| c.boats.get(*n).is_some())
            });
            for &rider in self.entities.riding.riders(vehicle) {
                let same = world
                    .as_ref()
                    .is_some_and(|(w, _)| self.members.get(&rider) == Some(w));
                let sits = found
                    && same
                    && !self.deaths.is_dead(rider)
                    && self.mode_of(rider) != GameMode::Spectator;
                if !sits {
                    gone.push(rider);
                }
            }
        }
        for rider in gone {
            self.entities.riding.dismount(rider);
        }
    }
}

/// Where the feet of the rider in `seat` of `aboard` riders are (`getPassengerAttachmentPoint`).
fn seat_of(
    kind: orewyn_shared::world::BoatKind,
    [x, y, z]: [f64; 3],
    yaw: f32,
    seat: usize,
    aboard: usize,
) -> [f64; 3] {
    let lift = if kind.is_raft() {
        HEIGHT * f64::from(0.888_888_9_f32)
    } else {
        HEIGHT / 3.0
    };
    let along = f64::from(match (aboard, seat) {
        (2.., 0) => 0.2_f32,
        (2.., _) => -0.6,
        _ if kind.has_chest() => 0.15,
        _ => 0.0,
    });
    let yaw = f64::from(yaw).to_radians();
    [
        x - along * yaw.sin(),
        y + lift - SEAT_DROP,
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
