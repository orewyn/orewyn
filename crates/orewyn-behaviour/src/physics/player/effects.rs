//! What the blocks do to a body that stands on them or passes through them,
//! and the count of its fall.

use super::Step;
use orewyn_shared::world::physics::Aabb;

use crate::vanilla::physics::block::{Inside, Kind, Traits};
use crate::vanilla::physics::collide::floor;

type Cell = [i32; 3];

/// The freezing of powder snow. Vanilla counts it once for each step of a
/// pass in which some block is met: the cells left behind are step 0, those
/// reached are step 1.
#[derive(Debug, Default)]
pub(in crate::physics) struct Cold {
    step: Option<usize>,
    pending: bool,
}

impl Step<'_> {
    fn stick(&mut self, by: [f64; 3]) {
        if !self.body.flying {
            self.body.fall = 0.0;
            self.body.stuck = Some(by.into());
        }
    }

    /// Honey slows a slide down its side.
    fn slide(&mut self, [x, y, z]: Cell) {
        let old = |v: f64| v / f64::from(0.98_f32) + 0.08;
        let new = |v: f64| (v - 0.08) * f64::from(0.98_f32);
        let [px, py, pz]: [f64; 3] = self.body.pos.into();
        let [vx, vy, vz]: [f64; 3] = self.body.velocity.into();
        let fall = old(vy);
        if self.body.on_ground || py > f64::from(y) + 0.9375 - 1.0e-7 || fall >= -0.08 {
            return;
        }
        let reach = 0.4375 + f64::from(self.body.build.width / 2.0);
        let off = |block: i32, at: f64| (f64::from(block) + 0.5 - at).abs() + 1.0e-7 > reach;
        if !(off(x, px) || off(z, pz)) {
            return;
        }
        let keep = if fall < -0.13 { -0.05 / fall } else { 1.0 };
        self.body.velocity = [vx * keep, new(-0.05), vz * keep].into();
        self.body.fall = 0.0;
    }

    /// A bubble column lifts or drags down.
    fn bubble(&mut self, [x, y, z]: Cell, down: bool) {
        if self.body.flying {
            return;
        }
        let above = self.blocks.block(x, y + 1, z);
        let open = above.is_none_or(|s| self.physics.shape(s).is_empty())
            && self.physics.traits_of(above).fluid.is_none();
        let (most, least, up) = if open {
            (1.8, -0.9, 0.1)
        } else {
            (0.7, -0.3, 0.06)
        };
        let vy = &mut self.body.velocity.y;
        *vy = if down {
            (*vy - 0.03).max(least)
        } else {
            (*vy + up).min(most)
        };
        if !open {
            self.body.fall = 0.0;
        }
    }

    fn inside(&mut self, at: Cell, traits: Traits, precise: bool) {
        match traits.inside {
            // As `Spider.makeStuckInBlock` of 26.4.1: the climbers pass through cobwebs.
            Inside::Web if self.body.clings.is_none() => self.stick(self.web_hold()),
            Inside::BerryBush => self.stick([0.8_f32, 0.75, 0.8].map(f64::from)),
            Inside::Honey => self.slide(at),
            Inside::PowderSnow => {
                let [x, y, z] = self.feet();
                let here = self.physics.traits_of(self.blocks.block(x, y, z));
                if here.kind == Kind::PowderSnow {
                    self.stick([0.9_f32, 1.5, 0.9].map(f64::from));
                }
                self.cold.pending = true;
            }
            Inside::Bubbles { down } if precise => self.bubble(at, down),
            Inside::Nothing | Inside::Web | Inside::Bubbles { .. } => {}
        }
        if traits.fluid.is_some_and(|f| !f.lava) {
            self.body.fall = 0.0;
        }
    }

    fn thaw_or_freeze(&mut self) {
        if std::mem::take(&mut self.cold.pending) {
            self.body.frozen = (self.body.frozen + 1).min(140);
            self.body.in_powder_snow = true;
        }
    }

    /// The blocks that the box touches on the way from one place to another.
    // complexity: 38, from before the limit (#1446)
    fn pass(&mut self, from: [f64; 3], to: [f64; 3], seen: &mut Vec<Cell>) {
        let target = self.bounds_at(to, self.body.pose).shrunk(1.0e-5);
        let far = (0..3).map(|a| (to[a] - from[a]).powi(2)).sum::<f64>() > 0.999_99_f64.powi(2);
        for (step, feet) in [from, to].into_iter().enumerate() {
            let area = self.bounds_at(feet, self.body.pose).shrunk(1.0e-5);
            let [low, high] = [area.min, area.max].map(<[f64; 3]>::from);
            let cells = |a: usize| floor(low[a])..=floor(high[a]);
            for x in cells(0) {
                for y in cells(1) {
                    for z in cells(2) {
                        if seen.contains(&[x, y, z]) {
                            continue;
                        }
                        let state = self.blocks.block(x, y, z);
                        let traits = self.physics.traits_of(state);
                        if traits.kind == Kind::Air {
                            continue;
                        }
                        seen.push([x, y, z]);
                        let min = [x, y, z].map(f64::from);
                        let block = Aabb {
                            min: min.into(),
                            max: min.map(|v| v + 1.0).into(),
                        };
                        // A long fall lands on powder snow: who stands on it
                        // is not in it.
                        let top = Aabb {
                            max: [block.max.x, min[1] + f64::from(0.9_f32), block.max.z].into(),
                            ..block
                        };
                        if traits.kind == Kind::PowderSnow
                            && self.body.fall > 2.5
                            && !area.intersects(&top)
                        {
                            continue;
                        }
                        let precise = far || target.intersects(&block);
                        let step = if from.map(f64::to_bits) == to.map(f64::to_bits) {
                            0
                        } else {
                            step
                        };
                        if self.cold.step.replace(step) != Some(step) {
                            self.thaw_or_freeze();
                        }
                        self.inside([x, y, z], traits, precise);
                    }
                }
            }
        }
    }

    /// Slime slows who walks on it.
    fn step_on(&mut self) {
        let [x, y, z] = self.under(0.2);
        let under = self.physics.traits_of(self.blocks.block(x, y, z));
        let rise = self.body.velocity.y.abs();
        if under.kind == Kind::Slime && rise < 0.1 && !self.body.keys.sneak {
            let keep = 0.4 + rise * 0.2;
            self.body.velocity.x *= keep;
            self.body.velocity.z *= keep;
        }
    }

    /// Applies what the blocks inside the box do to the body.
    pub(super) fn effects(&mut self) {
        if self.body.on_ground {
            self.step_on();
        }
        let mut moves = std::mem::take(&mut self.moved);
        if moves.is_empty() {
            moves.push((self.body.pos.into(), self.body.pos.into(), [0.0; 3]));
        }
        let mut seen = Vec::new();
        for &(from, to, wanted) in &moves {
            // Each axis on its own, in the order of the collision.
            let order = if wanted[0].abs() < wanted[2].abs() {
                [1, 2, 0]
            } else {
                [1, 0, 2]
            };
            let mut at = from;
            for axis in order {
                if (to[axis] - at[axis]).abs() > 0.0 {
                    let mut next = at;
                    next[axis] = to[axis];
                    self.pass(at, next, &mut seen);
                    at = next;
                }
            }
            if at.map(f64::to_bits) == from.map(f64::to_bits) {
                self.pass(from, to, &mut seen);
            }
        }
        self.thaw_or_freeze();
        self.count_fall(moves.iter().map(|(from, to, _)| to[1] - from[1]).sum());
    }

    fn count_fall(&mut self, rise: f64) {
        if rise < 0.0 {
            self.body.fall -= rise;
        }
        self.body.fall *= self.wet.fall_kept();
        if self.body.on_ground {
            self.body.fall = 0.0;
        }
    }

    /// Powder snow chills: the longer in it, the slower.
    pub(super) fn freeze(&mut self) {
        if !self.body.in_powder_snow {
            self.body.frozen = self.body.frozen.saturating_sub(2);
        }
        let [x, y, z] = self.under(0.2);
        let under = self.physics.traits_of(self.blocks.block(x, y, z));
        // In the air, freezing takes nothing from the walking speed.
        let part = f32::from(u16::try_from(self.body.frozen).unwrap_or(140)) / 140.0;
        self.body.chill = if under.kind == Kind::Air {
            0.0
        } else {
            0.05 * part
        };
    }
}
