//! A world for the tests: full blocks and materials in a map.

use alloc::collections::BTreeMap;
use alloc::vec::Vec;

use super::material::Material;
use super::{Push, Space, cell};

/// Air, and the blocks that a test puts there.
#[derive(Default)]
pub struct Blocks {
    /// The blocks that stop a player.
    pub solid: BTreeMap<[i32; 3], Material>,
    /// The blocks that do not.
    pub open: BTreeMap<[i32; 3], Material>,
    /// The player glides.
    pub gliding: bool,
    /// The longest motion that it collides; 0 for any.
    pub longest: f64,
}

impl Blocks {
    /// A floor with its top at y = 64.
    pub fn floor(state: &str) -> Self {
        let mut world = Self::default();
        for x in -8..40 {
            for z in -8..40 {
                world.solid.insert([x, 63, z], Material::of(state));
            }
        }
        world
    }

    /// The motion of a box along one axis before a block stops it.
    fn along(&self, feet: [f64; 3], height: f64, axis: usize, by: f64) -> f64 {
        let low = [feet[0] - 0.3, feet[1], feet[2] - 0.3];
        let high = [feet[0] + 0.3, feet[1] + height, feet[2] + 0.3];
        let mut left = by;
        for at in self.solid.keys() {
            let block = at.map(f64::from);
            let beside = (0..3)
                .filter(|a| *a != axis)
                .all(|a| low[a] < block[a] + 1.0 - 1e-7 && high[a] > block[a] + 1e-7);
            if !beside {
                continue;
            }
            if by > 0.0 && block[axis] >= high[axis] - 1e-7 {
                left = left.min((block[axis] - high[axis]).max(0.0));
            } else if by < 0.0 && block[axis] + 1.0 <= low[axis] + 1e-7 {
                left = left.max((block[axis] + 1.0 - low[axis]).min(0.0));
            }
        }
        left
    }
}

impl Space for Blocks {
    fn collide(&mut self, pushes: &[Push]) -> Option<Vec<[f64; 3]>> {
        let long = |v: &f64| self.longest > 0.0 && v.abs() > self.longest;
        assert!(!pushes.iter().any(|p| p.motion.iter().any(long)));
        Some(
            pushes
                .iter()
                .map(|p| {
                    let mut feet = p.feet;
                    let mut got = [0.0; 3];
                    for axis in [1, 0, 2] {
                        got[axis] = self.along(feet, p.height.into(), axis, p.motion[axis]);
                        feet[axis] += got[axis];
                    }
                    got
                })
                .collect(),
        )
    }

    fn materials(&mut self, at: &[[i32; 3]]) -> Option<Vec<Material>> {
        Some(
            at.iter()
                .map(|p| {
                    *self
                        .solid
                        .get(p)
                        .or_else(|| self.open.get(p))
                        .unwrap_or(&Material::PLAIN)
                })
                .collect(),
        )
    }

    fn gliding(&mut self) -> bool {
        self.gliding
    }

    fn crowd(&mut self) -> u8 {
        0
    }
}

#[test]
fn a_box_stops_at_the_floor() {
    let mut world = Blocks::floor("minecraft:stone");
    let push = Push {
        feet: [0.5, 64.5, 0.5],
        motion: [0.1, -1.0, 0.0],
        height: 1.8,
        on_ground: false,
    };
    assert_eq!(world.collide(&[push]), Some(alloc::vec![[0.1, -0.5, 0.0]]));
    assert_eq!(cell(-0.5), -1);
}
