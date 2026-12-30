//! The push of the currents, and what others than a player's tick ask of the fluids.

use orewyn_shared::world::physics::{Aabb, BlockReader};

use super::{Fluids, Wet};
use crate::physics::player::math::{add, length_squared, normalize};
use crate::physics::player::{Step, size};
use crate::vanilla::physics::VanillaPhysics;
use crate::vanilla::physics::collide::floor;

/// The push of the currents on a body that moves by `velocity`. Only a player keeps the
/// strength of a current; others take its direction.
fn push(wet: &Wet, velocity: [f64; 3], player: bool) -> [f64; 3] {
    let mut push = [0.0; 3];
    for (pool, scale) in [(wet.water, 0.014), (wet.lava, 0.002_333_333_333_333_333_5)] {
        if pool.count > 0 && length_squared(pool.current) >= f64::from(1.0e-5_f32) {
            let each = 1.0 / f64::from(pool.count);
            let mut current = pool.current.map(|v| v * each);
            if !player {
                current = normalize(current);
            }
            push = add(push, current.map(|v| v * scale));
        }
    }
    let [vx, _, vz] = velocity;
    let length = length_squared(push).sqrt();
    let (x, z) = (vx + push[0], vz + push[2]);
    if x * x + z * z < 9.0e-6
        && length > f64::from(1.0e-5_f32)
        && length < 0.004_500_000_000_000_000_5
    {
        push = normalize(push).map(|v| v * 0.004_500_000_000_000_000_5);
    }
    push
}

impl VanillaPhysics {
    /// What the currents around `body`, which is no player, add to its `velocity` in one
    /// tick.
    ///
    /// `ponytail:` lava runs as slowly in the Nether as elsewhere. Upgrade path: the caller
    /// says which dimension it is in.
    pub(in crate::physics) fn current_on(
        &self,
        blocks: &dyn BlockReader,
        body: Aabb,
        velocity: [f64; 3],
    ) -> [f64; 3] {
        let fluids = Fluids {
            physics: self,
            blocks,
        };
        // Where its eyes are only says whether they are under water.
        push(&fluids.survey(body, body.min.into()), velocity, false)
    }

    /// How high the water in the block at a position stands, and whether it is a source.
    pub(in crate::physics) fn water_at(
        &self,
        blocks: &dyn BlockReader,
        [x, y, z]: [i32; 3],
    ) -> Option<(f64, bool)> {
        let water = |at_y| {
            let fluid = self.traits_of(blocks.block(x, at_y, z)).fluid;
            fluid.filter(|f| !f.lava)
        };
        let fluid = water(y)?;
        let height = fluid.height(water(y.saturating_add(1)).is_some());
        Some((height, fluid.amount == 8 && !fluid.falling))
    }
}

impl Step<'_> {
    /// Whether any fluid is in the area.
    pub(in crate::physics::player) fn liquid_in(&self, area: Aabb) -> bool {
        let [low, high] = [area.min, area.max].map(<[f64; 3]>::from);
        let cells = |a: usize| floor(low[a])..=floor(high[a].ceil() - 1.0);
        cells(0).any(|x| cells(1).any(|y| cells(2).any(|z| self.traits([x, y, z]).fluid.is_some())))
    }

    /// Against a wall at the surface, a swimmer hops out.
    pub(in crate::physics::player) fn hop_out(&mut self, from: f64) {
        if !(self.body.keys.jump || self.body.swimming) || !self.body.wall {
            return;
        }
        let [x, y, z]: [f64; 3] = self.body.velocity.into();
        let there = self
            .bounds()
            .moved([x, y + f64::from(0.6_f32) - self.body.pos.y + from, z].into());
        if self
            .physics
            .no_collision(self.blocks, there, Some(self.who()))
            && !self.liquid_in(there)
        {
            self.body.velocity.y = f64::from(0.3_f32);
        }
    }

    /// Looks at the fluids and lets their currents push.
    pub(in crate::physics::player) fn soak(&mut self) {
        let [x, y, z]: [f64; 3] = self.body.pos.into();
        let eye = y + f64::from(size(self.body, self.body.pose).1);
        let fluids = Fluids {
            physics: self.physics,
            blocks: self.blocks,
        };
        self.wet = fluids.survey(self.bounds(), [x, eye, z]);
        // No current pushes a squid, or most swimmers.
        let held = self.body.swim.is_some_and(|s| !s.drifted);
        if self.body.flying || held || self.body.drifts {
            return;
        }
        // The drive is that of what is no player.
        let by = push(
            &self.wet,
            self.body.velocity.into(),
            self.body.drive.is_none(),
        );
        self.body.velocity = add(self.body.velocity.into(), by).into();
    }
}
