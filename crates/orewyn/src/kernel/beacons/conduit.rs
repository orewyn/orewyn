//! The conduit: its water, its frame and Conduit Power.
//!
//! `ponytail:` a full frame does not attack hostile mobs, as mobs have no health yet, and the
//! water of rain does not count, as there is no weather. Upgrade path: mob combat, and #256.

use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::physics::Aabb;

use crate::kernel::movement::Loaded;
use crate::kernel::partition::Position;
use crate::kernel::tick::State;
use crate::model::{Effect, EffectInstance};

/// Vanilla looks at the frame and gives the effect this often.
const EVERY: u64 = 40;
/// How often an active conduit hums.
const HUM: u64 = 80;
/// The frame blocks that a conduit needs.
const NEEDED: u8 = 16;
/// How long Conduit Power lasts after a player leaves.
const DURATION: i32 = 260;
/// Vanilla's `#conduit_effect_block`.
const FRAME: [&str; 4] = [
    "minecraft:prismarine",
    "minecraft:prismarine_bricks",
    "minecraft:sea_lantern",
    "minecraft:dark_prismarine",
];

/// Whether the block at this offset from a conduit is part of its frame: three rings of
/// five by five around it, one in each plane.
fn in_frame([x, y, z]: [i32; 3]) -> bool {
    let [ax, ay, az] = [x.abs(), y.abs(), z.abs()];
    if ax <= 1 && ay <= 1 && az <= 1 {
        return false;
    }
    (x == 0 && (ay == 2 || az == 2))
        || (y == 0 && (ax == 2 || az == 2))
        || (z == 0 && (ax == 2 || ay == 2))
}

impl State {
    /// One tick of the conduit at `pos`, which had `before` frame blocks in use. Returns
    /// those it has now; 0 while it is inactive.
    pub(super) fn tick_conduit(&mut self, world: &str, pos: Pos, before: u8) -> u8 {
        let mut size = before;
        if self.tick.is_multiple_of(EVERY) {
            size = self.frame(world, pos);
            if size > 0 && before == 0 {
                self.source_sound(world, pos, "conduit.activate");
            } else if size == 0 && before > 0 {
                self.source_sound(world, pos, "conduit.deactivate");
            }
            if size > 0 {
                self.give_conduit_power(world, pos, size);
            }
        }
        if size > 0 && self.tick.is_multiple_of(HUM) {
            self.source_sound(world, pos, "conduit.ambient");
        }
        size
    }

    /// The frame blocks of a conduit that stands in water with enough of them; else 0.
    fn frame(&self, world: &str, [x, y, z]: Pos) -> u8 {
        let Some(chunks) = self.chunks.get(world) else {
            return 0;
        };
        let (Some(registry), Some(physics)) = (chunks.registry(), &chunks.providers.physics) else {
            return 0;
        };
        let around = |r: i32| {
            (-r..=r).flat_map(move |dx| {
                (-r..=r).flat_map(move |dy| (-r..=r).map(move |dz| [dx, dy, dz]))
            })
        };
        let state = |[dx, dy, dz]: [i32; 3]| chunks.state([x + dx, y + dy, z + dz]);
        if !around(1).all(|at| state(at).is_some_and(|s| physics.is_water(s))) {
            return 0;
        }
        let frame = around(2)
            .filter(|&at| in_frame(at))
            .filter_map(|at| registry.block_name(state(at)?))
            .filter(|name| FRAME.contains(name))
            .count();
        let frame = u8::try_from(frame).unwrap_or(u8::MAX);
        if frame < NEEDED { 0 } else { frame }
    }

    /// Conduit Power for the players in water within 16 blocks for each 7 frame blocks.
    fn give_conduit_power(&mut self, world: &str, pos: Pos, frame: u8) {
        let range = i32::from(frame / 7 * 16);
        let centre = pos.map(f64::from);
        let low = centre.map(|v| v - f64::from(range));
        let high = centre.map(|v| v + f64::from(range) + 1.0);
        for player in self.players_in(world, low, high) {
            let Some(at) = self.parts.positions.get(&player).map(Position::block) else {
                continue;
            };
            // Between the blocks, as vanilla measures: the player's block to the conduit.
            let away: f64 = (0..3).map(|i| (at[i].floor() - centre[i]).powi(2)).sum();
            if away >= f64::from(range).powi(2) || !self.in_any_water(world, at) {
                continue;
            }
            self.living(player).add_effect(EffectInstance {
                ambient: true,
                ..EffectInstance::new(Effect::ConduitPower, 0, DURATION)
            });
        }
    }

    /// Whether the body of a player at `feet` touches water.
    fn in_any_water(&self, world: &str, [x, y, z]: [f64; 3]) -> bool {
        let Some(chunks) = self.chunks.get(world) else {
            return false;
        };
        chunks.providers.physics.as_ref().is_some_and(|physics| {
            let body = Aabb {
                min: [x - 0.3, y, z - 0.3],
                max: [x + 0.3, y + 1.8, z + 0.3],
            };
            physics.wet(&Loaded(Some(chunks)), body)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_frame_has_forty_two_places() {
        let places = (-2..=2)
            .flat_map(|x| (-2..=2).flat_map(move |y| (-2..=2).map(move |z| [x, y, z])))
            .filter(|&at| in_frame(at))
            .count();
        assert_eq!(places, 42);
    }
}
