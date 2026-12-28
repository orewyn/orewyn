//! A bobber in the water: it floats, a fish comes, and it bites.

use std::sync::Arc;

use orewyn_shared::world::behaviour::{BlockView as _, Pos};

use super::super::launch::{RADIANS, unit};
use super::{Bobber, between, water};
use crate::kernel::combat::{cos, sin};
use crate::kernel::drops::block_of;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{MetadataValue, SoundCategory};
use orewyn_contracts::Part;

/// The entity data index of whether a fish has bitten.
const BITING: u8 = 9;
/// Ticks out of water after which there is no open water to lose.
const MOST_OUT: u32 = 10;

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
        if self.cfg.parts.on(Part::Fishing) {
            self.catch_fish(player, world, bobber, position, velocity);
        }
    }

    fn catch_fish(
        &mut self,
        player: EntityId,
        world: &str,
        bobber: &mut Bobber,
        position: [f64; 3],
        velocity: &mut [f64; 3],
    ) {
        if bobber.pending.is_some() {
            return;
        }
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
                self.lose_bite(player, world, bobber);
            }
        } else if bobber.until_hooked > 0 {
            bobber.until_hooked -= step;
            if bobber.until_hooked > 0 {
                self.approach(player, world, bobber, position);
            } else if self.ask_bite(player, world, bobber) {
                self.bite(player, world, bobber, position);
                velocity[1] = dip(bobber);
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
            self.particles_by(player, "splash", spot, ([0.1, 0.0, 0.1], 0.0), count);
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
                self.particles_by(player, "bubble", below, spread, 1);
            }
            // With a count of 0 the spread is the velocity: the wake drifts to both sides.
            for side in [0.04, -0.04] {
                let drift = ([along * side, 0.01, -across * side], 1.0);
                self.particles_by(player, "fishing", spot, drift, 0);
            }
        }
    }

    pub(super) fn bite(
        &mut self,
        player: EntityId,
        world: &str,
        bobber: &mut Bobber,
        at: [f64; 3],
    ) {
        let pitch = 1.0
            + (between(&mut bobber.random, 0.0, 1.0) - between(&mut bobber.random, 0.0, 1.0)) * 0.4;
        let name = "entity.fishing_bobber.splash";
        self.sound_near(world, at, name, SoundCategory::Neutral, (0.25, pitch));
        let surface = [at[0], at[1] + 0.5, at[2]];
        for kind in ["bubble", "fishing"] {
            self.particles_by(player, kind, surface, ([0.25, 0.0, 0.25], 0.2), 6);
        }
        bobber.nibble = bobber.random.next_between(20, 40);
        self.show_biting(bobber, true);
    }

    pub(super) fn show_biting(&mut self, bobber: &Bobber, biting: bool) {
        if let Some(e) = self.entities.all.get_mut(&bobber.entity) {
            e.describe(vec![(BITING, MetadataValue::Bool(biting))]);
        }
    }

    fn water_under(&self, world: &str, [x, y, z]: [f64; 3]) -> bool {
        let below: Pos = block_of([x, y - 1.0, z]);
        let chunks = self.chunks.get(world);
        chunks.is_some_and(|c| c.state(below).is_some_and(|s| c.is_water(s)))
    }
}

/// How fast a bite pulls the bobber down.
pub(super) fn dip(bobber: &mut Bobber) -> f64 {
    -0.4 * f64::from(between(&mut bobber.random, 0.6, 1.0))
}
