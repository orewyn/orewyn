//! The fluids around a body.

mod push;

use orewyn_shared::world::physics::{Aabb, BlockReader};

use super::math::{add, normalize};
use crate::vanilla::physics::VanillaPhysics;
use crate::vanilla::physics::block::Kind;
use crate::vanilla::physics::collide::floor;

/// What a body finds of one fluid.
#[derive(Debug, Clone, Copy, Default)]
struct Pool {
    /// How far the surface is above the feet.
    height: f64,
    current: [f64; 3],
    count: u32,
}

/// The water and the lava around a body.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::physics) struct Wet {
    water: Pool,
    lava: Pool,
    pub eyes_in_water: bool,
}

impl Wet {
    pub(super) fn in_water(&self) -> bool {
        self.water.height > 0.0
    }

    pub(super) fn in_liquid(&self) -> bool {
        self.water.height > 0.0 || self.lava.height > 0.0
    }

    pub(super) fn deeper_than(&self, height: f64) -> bool {
        self.water.height > height || self.lava.height > height
    }

    pub(super) fn lava_deeper_than(&self, height: f64) -> bool {
        self.lava.height > height
    }

    /// What a fall keeps: water ends it, lava halves it.
    pub(super) fn fall_kept(&self) -> f64 {
        if self.water.height > 0.0 {
            0.0
        } else if self.lava.height > 0.0 {
            0.5
        } else {
            1.0
        }
    }
}

/// The horizontal neighbours.
const SIDES: [[i32; 2]; 4] = [[0, -1], [0, 1], [-1, 0], [1, 0]];

/// Where fluids are looked for: the blocks around a body.
#[derive(Clone, Copy)]
struct Fluids<'a> {
    physics: &'a VanillaPhysics,
    blocks: &'a dyn BlockReader,
}

impl Fluids<'_> {
    /// The eighths of the block at a position that `lava` or water fills; 0
    /// for none, `None` for the other fluid.
    fn amount(&self, [x, y, z]: [i32; 3], lava: bool) -> Option<u8> {
        match self.physics.traits_of(self.blocks.block(x, y, z)).fluid {
            None => Some(0),
            Some(f) if f.lava == lava => Some(f.amount),
            Some(_) => None,
        }
    }

    /// Whether the fluid has a wall to run down along.
    fn walled(&self, [x, y, z]: [i32; 3], [dx, dz]: [i32; 2], lava: bool) -> bool {
        let state = self.blocks.block(x, y, z);
        let traits = self.physics.traits_of(state);
        if traits.fluid.is_some_and(|f| f.lava == lava) || traits.kind == Kind::Ice {
            return false;
        }
        // Whether the shape covers the whole face on that side.
        let boxes = state.map_or(&[][..], |s| self.physics.shape(s));
        boxes.iter().any(|b| {
            let face = match (dx, dz) {
                (1, _) => b.max.x >= 1.0 && b.min.z <= 0.0 && b.max.z >= 1.0,
                (-1, _) => b.min.x <= 0.0 && b.min.z <= 0.0 && b.max.z >= 1.0,
                (_, 1) => b.max.z >= 1.0 && b.min.x <= 0.0 && b.max.x >= 1.0,
                _ => b.min.z <= 0.0 && b.min.x <= 0.0 && b.max.x >= 1.0,
            };
            face && b.min.y <= 0.0 && b.max.y >= 1.0
        })
    }

    /// The way the fluid at `at` runs.
    fn flow(&self, at: [i32; 3], lava: bool, amount: u8, falling: bool) -> [f64; 3] {
        let [x, y, z] = at;
        let own = f32::from(amount) / 9.0;
        let mut flow = [0.0_f64; 3];
        for [dx, dz] in SIDES {
            let next = [x + dx, y, z + dz];
            let Some(there) = self.amount(next, lava) else {
                continue;
            };
            let height = f32::from(there) / 9.0;
            let mut drop = 0.0_f32;
            if there > 0 {
                drop = own - height;
            } else if self
                .physics
                .traits_of(self.blocks.block(next[0], y, next[2]))
                .kind
                == Kind::Air
                || self.open(next)
            {
                let below = self.amount([next[0], y - 1, next[2]], lava).unwrap_or(0);
                if below > 0 {
                    drop = own - (f32::from(below) / 9.0 - 0.888_888_9);
                }
            }
            flow[0] += f64::from(f32::from(i8::try_from(dx).unwrap_or(0)) * drop);
            flow[2] += f64::from(f32::from(i8::try_from(dz).unwrap_or(0)) * drop);
        }
        if falling {
            let walled = SIDES.iter().any(|&side| {
                let next = [x + side[0], y, z + side[1]];
                self.walled(next, side, lava) || self.walled([next[0], y + 1, next[2]], side, lava)
            });
            if walled {
                flow = add(normalize(flow), [0.0, -6.0, 0.0]);
            }
        }
        normalize(flow)
    }

    /// Whether a fluid can pass the block: it has no shape.
    fn open(&self, [x, y, z]: [i32; 3]) -> bool {
        let state = self.blocks.block(x, y, z);
        state.is_none_or(|s| self.physics.shape(s).is_empty())
    }

    /// How the body in `bounds` with its eyes at `eyes` touches fluids.
    // complexity: 24, from before the limit (#1446)
    fn survey(&self, bounds: Aabb, eyes: [f64; 3]) -> Wet {
        let feet = bounds.min.y;
        let area = bounds.shrunk(0.001);
        let [at_x, eye, at_z] = eyes;
        let column = [floor(at_x), floor(at_z)];
        let mut wet = Wet::default();
        let [low, high] = [area.min, area.max].map(<[f64; 3]>::from);
        let cells = |a: usize| floor(low[a])..=floor(high[a].ceil() - 1.0);
        for x in cells(0) {
            for y in cells(1) {
                for z in cells(2) {
                    let state = self.blocks.block(x, y, z);
                    let Some(fluid) = self.physics.traits_of(state).fluid else {
                        continue;
                    };
                    let bottom = f64::from(y);
                    let above = self.amount([x, y + 1, z], fluid.lava);
                    let top = bottom + fluid.height(above.is_some_and(|a| a > 0));
                    if top < area.min.y {
                        continue;
                    }
                    if !fluid.lava && [x, z] == column && eye >= bottom && eye <= top {
                        wet.eyes_in_water = true;
                    }
                    let pool = if fluid.lava {
                        &mut wet.lava
                    } else {
                        &mut wet.water
                    };
                    pool.height = (top - feet).max(pool.height);
                    let mut flow = self.flow([x, y, z], fluid.lava, fluid.amount, fluid.falling);
                    if pool.height < 0.4 {
                        flow = flow.map(|v| v * pool.height);
                    }
                    pool.current = add(pool.current, flow);
                    pool.count += 1;
                }
            }
        }
        wet
    }
}
