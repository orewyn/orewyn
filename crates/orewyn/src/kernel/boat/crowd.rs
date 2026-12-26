//! Who is around a boat: players and mobs push it, and a mob that fits gets into a free seat
//! (`AbstractBoat.tick` and `Entity.push`).

use orewyn_shared::world::physics::Aabb;

use super::{Boat, HEIGHT, WIDTH};
use crate::kernel::entities::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;

/// How far to the sides a boat looks for what it meets, and how much lower its box is then.
const AROUND: f64 = 0.2;
const LOWER: f64 = 0.01;
/// The share of the direction that one push adds to a speed.
const PUSH: f64 = 0.05_f32 as f64;
/// The box of a player.
const PLAYER: [f64; 2] = [0.6, 1.8];
/// The mobs that live in water, which get into no boat.
const SWIMMERS: [&str; 8] = [
    "cod",
    "dolphin",
    "glow_squid",
    "pufferfish",
    "salmon",
    "squid",
    "tadpole",
    "tropical_fish",
];

/// What the push of one adds to the speed of the other, along x and z; the first gets the
/// opposite.
fn apart(from: [f64; 3], to: [f64; 3]) -> Option<[f64; 2]> {
    let (x, z) = (to[0] - from[0], to[2] - from[2]);
    let far = x.abs().max(z.abs());
    (far >= f64::from(0.01_f32)).then(|| {
        let far = far.sqrt();
        let scale = (1.0 / far).min(1.0) / far * PUSH;
        [x * scale, z * scale]
    })
}

/// A mob that a boat can meet.
struct Near {
    id: EntityId,
    position: [f64; 3],
    body: Aabb,
    boards: bool,
}

fn mob(id: EntityId, e: &Entity) -> Option<Near> {
    let build = e.living.as_ref().filter(|_| !e.wounds.is_dying())?.build;
    let width = f64::from(build.width);
    let kind = e.kind.info()?.name;
    Some(Near {
        id,
        position: e.position,
        body: Aabb::of_entity(e.position, width, f64::from(build.heights[0])),
        boards: e.vehicle.is_none() && width < WIDTH && !SWIMMERS.contains(&kind),
    })
}

impl Boat {
    /// The box in which it meets others.
    fn reach(&self) -> Aabb {
        let body = Aabb::of_entity(self.position, WIDTH, HEIGHT);
        Aabb {
            min: [
                body.min[0] - AROUND,
                body.min[1] + LOWER,
                body.min[2] - AROUND,
            ],
            max: [
                body.max[0] + AROUND,
                body.max[1] - LOWER,
                body.max[2] + AROUND,
            ],
        }
    }
}

impl State {
    /// Lets the boat that clients know as `id` meet the players, mobs and boats around it.
    pub(super) fn crowd_boat(&mut self, world: &str, number: u64, id: EntityId) {
        let Some(boat) = self.chunks.get(world).and_then(|c| c.boats.get(number)) else {
            return;
        };
        let (reach, at, kind) = (boat.reach(), boat.position, boat.kind);
        let under = boat.is_under_water();
        let riders = self.entities.riding.riders(id);
        let empty = riders.is_empty();
        let steered = riders.first().is_some_and(|r| self.members.contains_key(r));
        let mut push = [0.0_f64; 2];
        for player in self.players_touching(world, &reach, id) {
            if let Some([x, z]) = apart(at, player) {
                push = [push[0] - x, push[1] - z];
            }
        }
        let mobs: Vec<Near> = self
            .entities
            .all
            .iter()
            .filter(|(_, e)| e.world == world && e.vehicle != Some(id) && self.simulates(e))
            .filter_map(|(&mob_id, e)| mob(mob_id, e))
            .filter(|near| near.body.intersects(&reach))
            .collect();
        for near in mobs {
            if !steered && !under && near.boards && self.seat_mob(near.id, id, kind.seats()) {
                continue;
            }
            if let Some([x, z]) = apart(at, near.position) {
                push = [push[0] - x, push[1] - z];
                if let Some(e) = self.entities.all.get_mut(&near.id) {
                    e.velocity = [e.velocity[0] + x, e.velocity[1], e.velocity[2] + z];
                }
            }
        }
        for other in self.boats_touching(world, &reach, number) {
            if let Some([x, z]) = apart(at, other) {
                push = [push[0] - x, push[1] - z];
            }
        }
        // As vanilla, a boat that carries someone is not pushed.
        if !empty || push.iter().all(|p| p.abs() < f64::EPSILON) {
            return;
        }
        if let Some(chunks) = self.chunks.get_mut(world)
            && let Some(boat) = chunks.boats.get_mut(number)
        {
            boat.velocity = [
                boat.velocity[0] + push[0],
                boat.velocity[1],
                boat.velocity[2] + push[1],
            ];
        }
    }

    /// Where the players who reach into `area` are, but for those in the boat `id`.
    fn players_touching(&self, world: &str, area: &Aabb, id: EntityId) -> Vec<[f64; 3]> {
        let players = self.players.values().filter(|&&p| {
            self.members.get(&p).is_some_and(|w| w == world)
                && self.entities.riding.vehicle_of(p) != Some(id)
                && !self.deaths.is_dead(p)
                && self.mode_of(p) != GameMode::Spectator
        });
        players
            .filter_map(|p| Some(self.activity.positions.get(p)?.block()))
            .filter(|&at| Aabb::of_entity(at, PLAYER[0], PLAYER[1]).intersects(area))
            .collect()
    }

    fn boats_touching(&self, world: &str, area: &Aabb, but: u64) -> Vec<[f64; 3]> {
        let Some(chunks) = self.chunks.get(world) else {
            return Vec::new();
        };
        let near = chunks.boats.iter().filter(|&(n, b)| {
            n != but && Aabb::of_entity(b.position, WIDTH, HEIGHT).intersects(area)
        });
        near.map(|(_, b)| b.position).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::apart;

    #[test]
    fn a_push_points_away_and_is_no_stronger_far_off() {
        let near = apart([0.0; 3], [0.25, 0.0, 0.0]).map(|p| p[0]);
        let far = apart([0.0; 3], [4.0, 0.0, 0.0]).map(|p| p[0]);
        assert!(Some(0.0) < near && near < far, "{near:?} {far:?}");
        assert!(far.is_some_and(|p| (p - 0.05).abs() < 1.0e-6), "{far:?}");
        assert_eq!(apart([0.0; 3], [0.001, 1.0, 0.0]), None);
    }
}
