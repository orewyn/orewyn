//! What the client of the rider who steers says about its boat.

use orewyn_shared::world::physics::{Aabb, Physics};

use super::float::{GRAVITY, Sea};
use super::{HEIGHT, WIDTH};
use crate::kernel::flight::Steered;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::vehicle::chunk_at;
use crate::model::{PlayerCommand, Steering, VehicleMove};

/// The square of the distance from the tick's start that a boat may be moved to.
pub(crate) const TOO_FAST: f64 = 100.0;
/// The square of the distance by which the client's position may differ from what the blocks
/// allow.
pub(crate) const WRONG: f64 = 0.0625;

impl State {
    /// The boat that `player` steers: the world, the number and whether it is the first seat.
    fn steered(&self, player: EntityId) -> Option<(String, u64)> {
        let vehicle = self.entities.riding.vehicle_of(player)?;
        let first = self.entities.riding.riders(vehicle).first() == Some(&player);
        self.tracking.boat_world(vehicle).filter(|_| first)
    }

    /// Moves what `player` steers: a mount or a boat.
    pub(crate) fn steer_vehicle(&mut self, player: EntityId, to: Steering) {
        if !self.steer_mount(player, to) {
            self.steer_boat(player, to);
        }
    }

    /// Moves the boat that `player` steers, or puts the client's back where the kernel has it.
    fn steer_boat(&mut self, player: EntityId, to: Steering) {
        let Some((world, number)) = self.steered(player) else {
            return;
        };
        let Some(chunks) = self.chunks.get_mut(&world) else {
            return;
        };
        let physics = chunks.providers.physics.clone();
        let Some(mut boat) = chunks.boats.take(number) else {
            return;
        };
        let finite =
            to.position.iter().all(|v| v.is_finite()) && to.yaw.is_finite() && to.pitch.is_finite();
        // A boat that sits on something goes where that goes.
        let held = chunks.boats.held.contains(&number);
        let refused = held
            || !finite
            || squared(to.position, boat.start) > TOO_FAST
            || physics.is_some_and(|physics| {
                let sea = Sea {
                    chunks,
                    physics: &*physics,
                };
                blocked(&sea, &*physics, boat.position, to.position, boat.on_ground)
            });
        if refused {
            let back = PlayerCommand::MoveVehicle(Steering {
                position: boat.position,
                yaw: boat.yaw,
                pitch: boat.pitch,
                on_ground: boat.on_ground,
            });
            chunks.boats.put(number, boat);
            self.send_command(player, back);
            return;
        }
        let from = chunk_at(boat.position);
        boat.velocity = std::array::from_fn(|a| to.position[a] - boat.position[a]);
        boat.position = to.position;
        boat.yaw = to.yaw % 360.0;
        boat.pitch = to.pitch.clamp(-90.0, 90.0);
        boat.on_ground = to.on_ground;
        chunks.touch(from);
        chunks.touch(chunk_at(to.position));
        let was = boat.velocity;
        let moved = Steered {
            from: std::array::from_fn(|a| boat.position[a] - was[a]),
            to: boat.position,
            width: WIDTH,
            height: HEIGHT,
            gravity: boat.gravity.of(GRAVITY),
        };
        chunks.boats.put(number, boat);
        self.note_vehicle_floating(player, &moved);
        // Only a move that counts is a speed, which a spear reads.
        self.note_motion(player, [0.0; 3], was);
    }

    /// Whether a move of a vehicle counts, with the vehicle added to it: its sender steers,
    /// and after a cancel its client is back where the instance has the vehicle.
    pub(crate) fn driven(&mut self, player: EntityId, sent: &mut VehicleMove) -> bool {
        let Some(ride) = self.ride_of(player).filter(|r| r.steering) else {
            return false;
        };
        sent.ride = ride;
        match self.actions.ride_held.get(&player) {
            Some(&back) if squared(sent.to.position, back) > WRONG => false,
            _ => {
                self.actions.ride_held.remove(&player);
                true
            }
        }
    }

    /// Puts the client of a driver back where the instance has its vehicle, and holds its
    /// moves until it is there.
    pub(crate) fn put_vehicle_back(&mut self, player: EntityId) {
        if self.put_mount_back(player) {
            return;
        }
        let Some((world, number)) = self.steered(player) else {
            return;
        };
        let chunks = self.chunks.get_mut(&world);
        let Some(boat) = chunks.and_then(|c| c.boats.get_mut(number)) else {
            return;
        };
        let back = Steering {
            position: boat.position,
            yaw: boat.yaw,
            pitch: boat.pitch,
            on_ground: boat.on_ground,
        };
        self.actions.ride_held.insert(player, back.position);
        self.send_command(player, PlayerCommand::MoveVehicle(back));
    }

    /// The paddles that the client of the rider who steers moves.
    pub(crate) fn paddle_boat(&mut self, player: EntityId, paddles: [bool; 2]) {
        let Some((world, number)) = self.steered(player) else {
            return;
        };
        if let Some(boat) = self
            .chunks
            .get_mut(&world)
            .and_then(|c| c.boats.get_mut(number))
        {
            boat.paddle(paddles);
        }
    }
}

pub(crate) fn squared(a: [f64; 3], b: [f64; 3]) -> f64 {
    a.iter().zip(b).map(|(a, b)| (a - b) * (a - b)).sum()
}

/// Whether the blocks do not let a boat go from `from` to `to`.
fn blocked(
    sea: &Sea<'_>,
    physics: &dyn Physics,
    from: [f64; 3],
    to: [f64; 3],
    ground: bool,
) -> bool {
    let old = Aabb::of_entity(from.into(), WIDTH, HEIGHT);
    let new = Aabb::of_entity(to.into(), WIDTH, HEIGHT);
    let motion = std::array::from_fn(|a| to[a] - from[a]);
    let [x, _, z] = <[f64; 3]>::from(physics.collide(sea, old, motion.into(), 0.0, ground));
    // As vanilla, the height is not compared.
    let (dx, dz) = (motion[0] - x, motion[2] - z);
    (dx.mul_add(dx, dz * dz) > WRONG && physics.is_free(sea, old)) || physics.enters(sea, old, new)
}
