//! What a line and a small box meet: vanilla's `BlockGetter.clip` with the collision shapes,
//! and the water that a box is in.

use orewyn_shared::world::physics::{Aabb, BlockReader};

use crate::vanilla::physics::VanillaPhysics;

/// Vanilla moves both ends of a line by this share of it, outwards.
const NUDGE: f64 = 1.0e-7;
/// The share of the way at which vanilla asks whether it starts inside a shape.
const INSIDE: f64 = 0.001;
/// The most blocks that one line crosses: a line of a tick is far shorter.
const MAX_BLOCKS: usize = 256;

#[expect(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
fn floor(v: f64) -> i32 {
    v.floor() as i32
}

/// The walk of a line along one axis: the block, the next one, and the share of the line at
/// which it gets there.
struct Axis {
    block: i32,
    step: i32,
    next: f64,
    every: f64,
}

impl Axis {
    fn new(from: f64, to: f64) -> Self {
        let way = to - from;
        let step = if way > 0.0 {
            1
        } else if way < 0.0 {
            -1
        } else {
            0
        };
        let every = if step == 0 {
            f64::MAX
        } else {
            f64::from(step) / way
        };
        let part = from - from.floor();
        let next = every * if step > 0 { 1.0 - part } else { part };
        Self {
            block: floor(from),
            step,
            next: if step == 0 { f64::MAX } else { next },
            every,
        }
    }

    fn walk(&mut self) {
        self.block = self.block.saturating_add(self.step);
        self.next += self.every;
    }
}

impl VanillaPhysics {
    /// Where the line first meets the shape of a block that it crosses.
    pub(super) fn first_hit(
        &self,
        blocks: &dyn BlockReader,
        from: [f64; 3],
        to: [f64; 3],
    ) -> Option<[f64; 3]> {
        if from.map(f64::to_bits) == to.map(f64::to_bits) {
            return None;
        }
        let stretch = |a: f64, b: f64| a + -NUDGE * (b - a);
        let [fx, fy, fz] = from;
        let [tx, ty, tz] = to;
        let mut x = Axis::new(stretch(fx, tx), stretch(tx, fx));
        let mut y = Axis::new(stretch(fy, ty), stretch(ty, fy));
        let mut z = Axis::new(stretch(fz, tz), stretch(tz, fz));
        for _ in 0..MAX_BLOCKS {
            let block = [x.block, y.block, z.block];
            if let Some(hit) = self.hit_block(blocks, block, from, to) {
                return Some(hit);
            }
            if x.next > 1.0 && y.next > 1.0 && z.next > 1.0 {
                break;
            }
            if x.next < y.next {
                if x.next < z.next {
                    x.walk();
                } else {
                    z.walk();
                }
            } else if y.next < z.next {
                y.walk();
            } else {
                z.walk();
            }
        }
        None
    }

    fn hit_block(
        &self,
        blocks: &dyn BlockReader,
        [x, y, z]: [i32; 3],
        from: [f64; 3],
        to: [f64; 3],
    ) -> Option<[f64; 3]> {
        let shape = self.shape(blocks.block(x, y, z)?);
        let origin = [f64::from(x), f64::from(y), f64::from(z)];
        let way = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
        let along = |t: f64| {
            [
                from[0] + t * way[0],
                from[1] + t * way[1],
                from[2] + t * way[2],
            ]
        };
        let start = along(INSIDE);
        let inside =
            |b: &Aabb| (0..3).all(|a| b.min.get(a) <= start.get(a) && start.get(a) < b.max.get(a));
        if shape.iter().any(|b| inside(&b.moved(origin))) {
            return Some(start);
        }
        let mut best = None;
        for b in shape {
            let limit = best.unwrap_or(1.0);
            best = b.moved(origin).entered(from, to, limit).or(best);
        }
        best.map(along)
    }

    /// Whether the surface of water in a block that `body` touches is above its feet.
    pub(super) fn water_reaches(&self, blocks: &dyn BlockReader, body: Aabb) -> bool {
        let body = body.shrunk(0.001);
        let water = |x, y, z| {
            let fluid = self.traits_of(blocks.block(x, y, z)).fluid;
            fluid.filter(|f| !f.lava)
        };
        let range = |a: usize| {
            let lo = body.min.get(a).copied().map_or(0, floor);
            let hi = body.max.get(a).copied().map_or(0, floor);
            lo..=hi.min(lo.saturating_add(4))
        };
        range(0).any(|x| {
            range(1).any(|y| {
                range(2).any(|z| {
                    water(x, y, z).is_some_and(|f| {
                        let surface = if water(x, y + 1, z).is_some() {
                            1.0
                        } else {
                            f64::from(f32::from(f.amount) / 9.0)
                        };
                        f64::from(y) + surface >= body.min[1]
                    })
                })
            })
        })
    }
}
