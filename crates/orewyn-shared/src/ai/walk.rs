//! Walking a path, as in vanilla 26.4.1: head for the next node, and jump when it is above a step.

use alloc::vec::Vec;

use crate::world::paths::FoundPath;
use crate::world::physics::{BUOYANCY, Drive};
use crate::world::{BlockPos, Vec3};

/// What a mob that walks steps up without a jump: vanilla's default `step_height`.
const STEP_HEIGHT: f64 = 0.6;

/// The block that a position is in: what a path leads to.
#[must_use]
pub fn block_of(position: impl Into<Vec3>) -> BlockPos {
    #[allow(clippy::cast_possible_truncation, reason = "a world is far smaller")]
    <[f64; 3]>::from(position.into())
        .map(|v| libm::floor(v) as i32)
        .into()
}

/// How far a mob is along one path.
#[derive(Debug, Clone, PartialEq)]
pub struct Walk {
    nodes: Vec<BlockPos>,
    next: usize,
}

/// The place in the node that a mob of this width heads for.
fn centre(node: BlockPos, width: f32) -> Vec3 {
    let half = f64::from(libm::floorf(width + 1.0)) * 0.5;
    let [x, y, z] = <[i32; 3]>::from(node).map(f64::from);
    Vec3::new(x + half, y, z + half)
}

fn flat_distance_sq(a: Vec3, b: Vec3) -> f64 {
    let (x, z) = (a.x - b.x, a.z - b.z);
    x * x + z * z
}

impl Walk {
    /// Walks `path` from its start.
    #[must_use]
    pub fn new(path: &FoundPath) -> Self {
        Self {
            nodes: path.nodes.clone(),
            next: 0,
        }
    }

    /// Whether the node ahead is behind the mob: a path asked for some ticks ago starts
    /// where the mob was.
    fn passed(&self, position: Vec3, width: f32) -> bool {
        let at = |i: usize| self.nodes.get(i).map(|n| centre(*n, width));
        let (Some(node), Some(after)) = (at(self.next), at(self.next + 1)) else {
            return false;
        };
        flat_distance_sq(position, after) < flat_distance_sq(node, after)
    }

    fn reached(&self, position: Vec3, width: f32) -> bool {
        let near = f64::from(if width > 0.75 {
            width / 2.0
        } else {
            0.75 - width / 2.0
        });
        self.nodes.get(self.next).is_some_and(|node| {
            let to = centre(*node, width);
            (position.x - to.x).abs() < near
                && (position.z - to.z).abs() < near
                && (position.y - to.y).abs() < 1.0
        })
    }

    /// The middle of the floor of the node ahead, where a mob of this width heads.
    #[must_use]
    pub fn ahead(&self, width: f32) -> Option<Vec3> {
        self.nodes.get(self.next).map(|node| centre(*node, width))
    }

    /// Which way a mob at `position` that flies heads up or down for the node ahead: 1,
    /// -1 or 0, as in vanilla. Call it after [`Walk::steer`].
    #[must_use]
    pub fn climb(&self, position: impl Into<Vec3>) -> f32 {
        let Some(node) = self.nodes.get(self.next) else {
            return 0.0;
        };
        let up = f64::from(node.y) - position.into().y;
        if up.abs() < 1.0e-5 {
            0.0
        } else if up > 0.0 {
            1.0
        } else {
            -1.0
        }
    }

    /// What a fish at `position` that swims at `speed` adds upwards for the node ahead, as vanilla
    /// does. Call it after [`Walk::steer`].
    #[must_use]
    pub fn lift(&self, position: impl Into<Vec3>, width: f32, speed: f32) -> f32 {
        let Some(to) = self.ahead(width) else {
            return 0.0;
        };
        let Vec3 { x, y, z } = to - position.into();
        let far = libm::sqrt(x * x + y * y + z * z);
        #[allow(clippy::cast_possible_truncation, reason = "a part of 1")]
        let up = (y / far.max(1.0e-5)) as f32;
        speed * up * 0.1
    }

    /// As [`Walk::steer`] for a fish that swims along a path of [`PathMode::Swim`], with
    /// its eyes under water. Vanilla's fish swim at 0.7 and ease to it by an eighth each
    /// tick. `None` once the path is swum: stay with [`Drive::AFLOAT`].
    ///
    /// [`PathMode::Swim`]: crate::world::paths::PathMode::Swim
    pub fn swim(
        &mut self,
        position: impl Into<Vec3>,
        width: f32,
        speed: f32,
    ) -> Option<(f32, Drive)> {
        let position = position.into();
        let (yaw, mut drive) = self.steer(position, width, speed)?;
        drive.jump = false;
        drive.flight = Some(self.lift(position, width, speed) + BUOYANCY);
        Some((yaw, drive))
    }

    /// The yaw and the inputs for a mob at `position` that walks at `speed`, its movement
    /// speed attribute. `None` once the path is walked: stop the mob with a default
    /// [`Drive`]. Call it in every tick that the mob moves.
    pub fn steer(
        &mut self,
        position: impl Into<Vec3>,
        width: f32,
        speed: f32,
    ) -> Option<(f32, Drive)> {
        let position = position.into();
        while self.reached(position, width) || self.passed(position, width) {
            self.next += 1;
        }
        let to = centre(*self.nodes.get(self.next)?, width);
        let Vec3 { x, y, z } = to - position;
        #[allow(clippy::cast_possible_truncation, reason = "an angle in degrees fits")]
        let yaw = libm::atan2(z, x).to_degrees() as f32 - 90.0;
        let drive = Drive {
            side: 0.0,
            ahead: speed,
            speed,
            jump: y > STEP_HEIGHT && x * x + z * z < f64::from(width.max(1.0)),
            floats: true,
            flight: None,
        };
        Some((yaw, drive))
    }

    /// As [`Walk::steer`] for a mob that flies along a path of [`PathMode::Fly`]. It heads up or
    /// down to the node ahead and no gravity pulls it. `speed` is vanilla's flying speed attribute
    /// in the air, 0.6 for a bee, and its movement speed, 0.3, on the ground. `None` once the path
    /// is walked: hover with [`Drive::HOVER`].
    ///
    /// [`PathMode::Fly`]: crate::world::paths::PathMode::Fly
    pub fn fly(
        &mut self,
        position: impl Into<Vec3>,
        width: f32,
        speed: f32,
    ) -> Option<(f32, Drive)> {
        let position = position.into();
        let (yaw, drive) = self.steer(position, width, speed)?;
        Some((yaw, drive.flying(self.climb(position))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn walk(nodes: &[[i32; 3]]) -> Walk {
        Walk::new(&FoundPath {
            nodes: nodes.iter().map(|n| BlockPos::from(*n)).collect(),
            target: BlockPos::default(),
            reached: true,
            distance: 0.0,
            climb_to: None,
        })
    }

    #[test]
    fn a_position_is_in_the_block_below_and_west_of_it() {
        assert_eq!(block_of([-0.5, 63.0, 2.9]), BlockPos::new(-1, 63, 2));
    }

    #[test]
    fn a_mob_faces_the_next_node_and_stops_at_the_end() {
        let mut path = walk(&[[0, 0, 0], [0, 0, 1]]);
        // At the first node, so it heads south: yaw 0.
        let (yaw, drive) = path.steer([0.5, 0.0, 0.5], 0.6, 0.25).unwrap_or_default();
        assert!(yaw.abs() < 0.001 && !drive.jump, "{yaw} {drive:?}");
        assert_eq!((drive.ahead, drive.speed), (0.25, 0.25));
        assert_eq!(path.steer([0.5, 0.0, 1.5], 0.6, 0.25), None);
    }

    #[test]
    fn a_mob_jumps_when_it_is_next_to_a_higher_node() {
        let mut path = walk(&[[1, 1, 0]]);
        let (yaw, drive) = path.steer([0.7, 0.0, 0.5], 0.6, 0.25).unwrap_or_default();
        assert!((yaw + 90.0).abs() < 0.001 && drive.jump, "{yaw} {drive:?}");
    }

    #[test]
    fn a_flier_heads_up_or_down_to_the_next_node() {
        let path = walk(&[[0, 2, 0]]);
        let ways = [0.0, 3.0, 2.0].map(|y| path.climb([0.5, y, 0.5]));
        assert_eq!(
            ways.map(f32::to_bits),
            [1.0_f32, -1.0, 0.0].map(f32::to_bits)
        );
        assert_eq!(walk(&[]).climb([0.0; 3]).to_bits(), 0);
    }

    #[test]
    fn a_node_behind_the_mob_is_skipped() {
        let mut path = walk(&[[0, 0, 0], [1, 0, 0], [2, 0, 0]]);
        // Past the middle of the first node: it goes on east and does not turn back.
        let (yaw, _) = path.steer([1.1, 0.0, 0.5], 0.6, 0.25).unwrap_or_default();
        assert!((yaw + 90.0).abs() < 0.001, "{yaw}");
    }
}
