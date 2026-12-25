//! A bobber in the water: it floats, a fish comes, and it bites: `FishingHook.catchingFish`.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{BlockView as _, Pos};

use super::super::launch::{RADIANS, unit};
use super::{Bobber, between, block_of, water};
use crate::kernel::combat::{cos, sin};
use crate::kernel::partition::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{MetadataValue, PlayerCommand, SoundCategory};

/// The entity data index of whether a fish has bitten.
const BITING: u8 = 9;
/// Ticks out of water after which there is no open water to lose.
const MOST_OUT: u32 = 10;
/// How far a particle of the water is seen.
const SEEN: f64 = 32.0;

impl State {
    /// One tick of a bobber in the water.
    pub(super) fn float(
        &mut self,
        player: EntityId,
        world: &str,
        bobber: &mut Bobber,
        depth: f64,
        position: [f64; 3],
        velocity: &mut [f64; 3],
    ) {
        let block = block_of(position);
        let mut off = position[1] + velocity[1] - f64::from(block[1]) - depth;
        if off.abs() < 0.01 {
            off += off.signum() * 0.1;
        }
        *velocity = [
            velocity[0] * 0.9,
            velocity[1] - off * unit(&mut bobber.random) * 0.2,
            velocity[2] * 0.9,
        ];
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        if bobber.nibble > 0 || bobber.until_hooked > 0 {
            let physics = chunks.providers.physics.as_ref().map(Arc::clone);
            bobber.open_water = bobber.open_water
                && bobber.out_of_water < MOST_OUT
                && physics.is_some_and(|p| water::is_open(chunks, &*p, block));
        } else {
            bobber.open_water = true;
        }
        if depth <= 0.0 {
            bobber.out_of_water = MOST_OUT.min(bobber.out_of_water + 1);
            return;
        }
        bobber.out_of_water = bobber.out_of_water.saturating_sub(1);
        if bobber.nibble > 0 {
            // The bite drags the bobber down.
            velocity[1] -= 0.1 * unit(&mut bobber.random) * unit(&mut bobber.random);
        }
        self.catch_fish(player, world, bobber, position, velocity);
    }

    fn catch_fish(
        &mut self,
        player: EntityId,
        world: &str,
        bobber: &mut Bobber,
        position: [f64; 3],
        velocity: &mut [f64; 3],
    ) {
        let [x, y, z] = block_of(position);
        let above = [x, y + 1, z];
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let mut step = 1;
        if unit(&mut bobber.random) < 0.25 && chunks.rains_at(above) {
            step += 1;
        }
        let sky = chunks.light(above).is_none_or(|(sky, _)| sky == 15);
        if unit(&mut bobber.random) < 0.5 && !sky {
            step -= 1;
        }
        if bobber.nibble > 0 {
            bobber.nibble -= 1;
            if bobber.nibble <= 0 {
                bobber.until_lured = 0;
                bobber.until_hooked = 0;
                self.show_biting(bobber, false);
            }
        } else if bobber.until_hooked > 0 {
            bobber.until_hooked -= step;
            if bobber.until_hooked > 0 {
                self.approach(player, world, bobber, position);
            } else {
                self.bite(player, world, bobber, position);
                velocity[1] = -0.4 * f64::from(between(&mut bobber.random, 0.6, 1.0));
            }
        } else if bobber.until_lured > 0 {
            bobber.until_lured -= step;
            self.lure(player, world, bobber, position);
            if bobber.until_lured <= 0 {
                bobber.fish_angle = between(&mut bobber.random, 0.0, 360.0);
                bobber.until_hooked = bobber.random.next_between(20, 80);
            }
        } else {
            bobber.until_lured = bobber.random.next_between(100, 600) - bobber.lure;
        }
    }

    /// The splashes of a fish that is not coming yet, more often as it nears.
    fn lure(&mut self, player: EntityId, world: &str, bobber: &mut Bobber, at: [f64; 3]) {
        let left = bobber.until_lured;
        let chance = 0.15
            + match left {
                ..20 => f64::from(20 - left) * 0.05,
                20..40 => f64::from(40 - left) * 0.02,
                40..60 => f64::from(60 - left) * 0.01,
                _ => 0.0,
            };
        if unit(&mut bobber.random) >= chance {
            return;
        }
        let angle = f64::from(between(&mut bobber.random, 0.0, 360.0) * RADIANS);
        let far = f64::from(between(&mut bobber.random, 25.0, 60.0)) * 0.1;
        let spot = [
            at[0] + f64::from(sin(angle)) * far,
            at[1].floor() + 1.0,
            at[2] + f64::from(cos(angle)) * far,
        ];
        if self.water_under(world, spot) {
            let count = 2 + bobber.random.next_below(2);
            self.show_particles(player, "splash", spot, ([0.1, 0.0, 0.1], 0.0), count);
        }
    }

    /// The wake of a fish that swims up to the bobber.
    fn approach(&mut self, player: EntityId, world: &str, bobber: &mut Bobber, at: [f64; 3]) {
        let random = &mut bobber.random;
        let turn = 9.188 * (unit(random) - unit(random));
        #[expect(clippy::cast_possible_truncation, reason = "an angle in degrees")]
        let turn = turn as f32;
        bobber.fish_angle += turn;
        let angle = f64::from(bobber.fish_angle * RADIANS);
        let far = f64::from(bobber.until_hooked) * 0.1;
        let spot = [
            at[0] + f64::from(sin(angle)) * far,
            at[1].floor() + 1.0,
            at[2] + f64::from(cos(angle)) * far,
        ];
        if self.water_under(world, spot) {
            let (across, along) = (sin(angle), cos(angle));
            if unit(&mut bobber.random) < 0.15 {
                let below = [spot[0], spot[1] - 0.1, spot[2]];
                let spread = ([across, 0.1, along], 0.0);
                self.show_particles(player, "bubble", below, spread, 1);
            }
            // With a count of 0 the spread is the velocity: the wake drifts to both sides.
            for side in [0.04, -0.04] {
                let drift = ([along * side, 0.01, -across * side], 1.0);
                self.show_particles(player, "fishing", spot, drift, 0);
            }
        }
    }

    fn bite(&mut self, player: EntityId, world: &str, bobber: &mut Bobber, at: [f64; 3]) {
        let pitch = 1.0
            + (between(&mut bobber.random, 0.0, 1.0) - between(&mut bobber.random, 0.0, 1.0)) * 0.4;
        let name = "entity.fishing_bobber.splash";
        self.sound_near(world, at, name, SoundCategory::Neutral, (0.25, pitch));
        let surface = [at[0], at[1] + 0.5, at[2]];
        for kind in ["bubble", "fishing"] {
            self.show_particles(player, kind, surface, ([0.25, 0.0, 0.25], 0.2), 6);
        }
        bobber.nibble = bobber.random.next_between(20, 40);
        self.show_biting(bobber, true);
    }

    fn show_biting(&mut self, bobber: &Bobber, biting: bool) {
        if let Some(e) = self.entities.all.get_mut(&bobber.entity) {
            e.describe(vec![(BITING, MetadataValue::Bool(biting))]);
        }
    }

    fn water_under(&self, world: &str, [x, y, z]: [f64; 3]) -> bool {
        let below: Pos = block_of([x, y - 1.0, z]);
        let chunks = self.chunks.get(world);
        chunks.is_some_and(|c| c.state(below).is_some_and(|s| c.is_water(s)))
    }

    /// Shows particles to the players near the line of `player`.
    fn show_particles(
        &mut self,
        player: EntityId,
        name: &str,
        position: [f64; 3],
        (spread, speed): ([f32; 3], f32),
        count: u32,
    ) {
        let Some(world) = self.members.get(&player) else {
            return;
        };
        let near: Vec<EntityId> = self
            .players
            .values()
            .copied()
            .filter(|p| {
                let there = self.members.get(p) == Some(world);
                let at = self.parts.positions.get(p).map(Position::block);
                there
                    && at.is_some_and(|at| {
                        let far = at.iter().zip(position).map(|(a, b)| (a - b).powi(2));
                        far.sum::<f64>() < SEEN * SEEN
                    })
            })
            .collect();
        for other in near {
            let command = PlayerCommand::Particle {
                name: name.to_owned(),
                position,
                spread,
                speed,
                count,
            };
            self.send_command(other, command);
        }
    }
}
