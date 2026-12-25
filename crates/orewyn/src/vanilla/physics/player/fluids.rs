//! The fluids around a body, and the push of their currents.

use super::Step;
use super::math::{add, floor, length_squared, normalize};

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
pub(in crate::vanilla::physics) struct Wet {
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

impl Step<'_> {
    /// The eighths of the block at a position that `lava` or water fills; 0
    /// for none, `None` for the other fluid.
    fn amount(&self, [x, y, z]: [i32; 3], lava: bool) -> Option<u8> {
        match self.physics.traits_of(self.blocks.block(x, y, z)).fluid {
            None => Some(0),
            Some(f) if f.lava == lava => Some(f.amount),
            Some(_) => None,
        }
    }

    /// The height of a fluid in its block: full under more of the same.
    fn surface(&self, [x, y, z]: [i32; 3], lava: bool, amount: u8) -> f64 {
        match self.amount([x, y + 1, z], lava) {
            Some(above) if above > 0 => 1.0,
            _ => f64::from(f32::from(amount) / 9.0),
        }
    }

    /// Whether the fluid has a wall to run down along.
    fn walled(&self, [x, y, z]: [i32; 3], [dx, dz]: [i32; 2], lava: bool) -> bool {
        let state = self.blocks.block(x, y, z);
        let traits = self.physics.traits_of(state);
        if traits.fluid.is_some_and(|f| f.lava == lava) || traits.kind == super::Kind::Ice {
            return false;
        }
        // Whether the shape covers the whole face on that side.
        let boxes = state.map_or(&[][..], |s| self.physics.shape(s));
        boxes.iter().any(|b| {
            let face = match (dx, dz) {
                (1, _) => b.max[0] >= 1.0 && b.min[2] <= 0.0 && b.max[2] >= 1.0,
                (-1, _) => b.min[0] <= 0.0 && b.min[2] <= 0.0 && b.max[2] >= 1.0,
                (_, 1) => b.max[2] >= 1.0 && b.min[0] <= 0.0 && b.max[0] >= 1.0,
                _ => b.min[2] <= 0.0 && b.min[0] <= 0.0 && b.max[0] >= 1.0,
            };
            face && b.min[1] <= 0.0 && b.max[1] >= 1.0
        })
    }

    /// `FlowingFluid.getFlow`: the way the fluid at `at` runs.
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
                == super::Kind::Air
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

    /// `EntityFluidInteraction.update`.
    // complexity: 24, from before the limit (#1446)
    fn survey(&self) -> Wet {
        let feet = self.bounds().min[1];
        let area = self.bounds().shrunk(0.001);
        let eye = self.body.pos[1] + f64::from(super::size(self.body, self.body.pose).1);
        let column = [floor(self.body.pos[0]), floor(self.body.pos[2])];
        let mut wet = Wet::default();
        let cells = |a: usize| floor(area.min[a])..=floor(area.max[a].ceil() - 1.0);
        for x in cells(0) {
            for y in cells(1) {
                for z in cells(2) {
                    let state = self.blocks.block(x, y, z);
                    let Some(fluid) = self.physics.traits_of(state).fluid else {
                        continue;
                    };
                    let bottom = f64::from(y);
                    let top = bottom + self.surface([x, y, z], fluid.lava, fluid.amount);
                    if top < area.min[1] {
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

    /// Looks at the fluids and lets their currents push.
    pub(super) fn soak(&mut self) {
        self.wet = self.survey();
        // `WaterAnimal.isPushedByFluid`: no current pushes a fish or a squid.
        if self.body.flying || self.body.swims || self.body.drifts {
            return;
        }
        let mut push = [0.0; 3];
        for (pool, scale) in [
            (self.wet.water, 0.014),
            (self.wet.lava, 0.002_333_333_333_333_333_5),
        ] {
            if pool.count > 0 && length_squared(pool.current) >= f64::from(1.0e-5_f32) {
                let each = 1.0 / f64::from(pool.count);
                let mut current = pool.current.map(|v| v * each);
                // Only a player keeps the strength of the current; others take its direction.
                if self.body.drive.is_some() {
                    current = normalize(current);
                }
                push = add(push, current.map(|v| v * scale));
            }
        }
        let [vx, _, vz] = self.body.velocity;
        let length = length_squared(push).sqrt();
        let (x, z) = (vx + push[0], vz + push[2]);
        if x * x + z * z < 9.0e-6
            && length > f64::from(1.0e-5_f32)
            && length < 0.004_500_000_000_000_000_5
        {
            push = normalize(push).map(|v| v * 0.004_500_000_000_000_000_5);
        }
        self.body.velocity = add(self.body.velocity, push);
    }
}
