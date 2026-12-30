//! What a line and a small box meet: the hit on collision or outline shapes and fluids, and the
//! water that a box is in.

use orewyn_shared::world::behaviour::Side;
use orewyn_shared::world::physics::{Aabb, BlockReader};
use orewyn_shared::world::rays::{BlockHit, Blocks, Fluids, MAX_RAY_BLOCKS, Shape};

use crate::vanilla::physics::VanillaPhysics;
use crate::vanilla::physics::collide::floor;
use walk::walk;

mod walk;

/// The share of the way at which vanilla asks whether it starts inside a shape.
const INSIDE: f64 = 0.001;
/// The most blocks that one line crosses: a line of a tick is far shorter.
const MAX_BLOCKS: usize = 256;

/// Where the line meets one of `boxes`, which lie at `origin`: the share of the way, and the
/// side. A line that starts inside one hits at once, as vanilla has it.
fn meets(boxes: &[Aabb], origin: [f64; 3], from: [f64; 3], to: [f64; 3]) -> Option<(f64, Side)> {
    let way = [to[0] - from[0], to[1] - from[1], to[2] - from[2]];
    let start = point(from, to, INSIDE);
    let inside = |b: &Aabb| {
        let [low, high] = [b.min, b.max].map(<[f64; 3]>::from);
        (0..3).all(|a| low.get(a) <= start.get(a) && start.get(a) < high.get(a))
    };
    if boxes.iter().any(|b| inside(&b.moved(origin.into()))) {
        return Some((INSIDE, against(way)));
    }
    let mut best: Option<(f64, Side)> = None;
    for b in boxes {
        let limit = best.map_or(1.0, |(t, _)| t);
        best = b
            .moved(origin.into())
            .entered_by(from.into(), to.into(), limit)
            .or(best);
    }
    best
}

/// The point at the share `t` of the way.
fn point(from: [f64; 3], to: [f64; 3], t: f64) -> [f64; 3] {
    let at = |a: f64, b: f64| a + t * (b - a);
    [at(from[0], to[0]), at(from[1], to[1]), at(from[2], to[2])]
}

/// The side that faces back along `way`.
fn against([x, y, z]: [f64; 3]) -> Side {
    if y.abs() >= x.abs() && y.abs() >= z.abs() {
        if y > 0.0 { Side::Down } else { Side::Up }
    } else if x.abs() > z.abs() {
        if x > 0.0 { Side::West } else { Side::East }
    } else if z > 0.0 {
        Side::North
    } else {
        Side::South
    }
}

fn origin([x, y, z]: [i32; 3]) -> [f64; 3] {
    [f64::from(x), f64::from(y), f64::from(z)]
}

impl VanillaPhysics {
    /// Where the line first meets the shape of a block that it crosses.
    pub(super) fn first_hit(
        &self,
        blocks: &dyn BlockReader,
        from: [f64; 3],
        to: [f64; 3],
    ) -> Option<[f64; 3]> {
        walk(from, to, MAX_BLOCKS, |block| {
            let [x, y, z] = block;
            let shape = self.shape(blocks.block(x, y, z)?);
            meets(shape, origin(block), from, to).map(|(t, _)| point(from, to, t))
        })
    }

    /// The first block that `what` names, with the shape of its block or of its fluid,
    /// whichever the line meets first.
    pub(super) fn traced(
        &self,
        blocks: &dyn BlockReader,
        from: [f64; 3],
        to: [f64; 3],
        what: &Blocks,
    ) -> Option<BlockHit> {
        walk(from, to, MAX_RAY_BLOCKS, |pos| {
            let [x, y, z] = pos;
            let state = blocks.block(x, y, z)?;
            if what.through.contains(&state) {
                return None;
            }
            let shape = match what.shape {
                Shape::Collision => self.shape(state),
                Shape::Outline => self.outlines.of(state),
            };
            let fluid = self.fluid_box(blocks, pos, state, what.fluids);
            let at = origin(pos);
            [
                meets(shape, at, from, to),
                fluid.and_then(|b| meets(&[b], at, from, to)),
            ]
            .into_iter()
            .flatten()
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(t, face)| BlockHit {
                pos: pos.into(),
                face,
                point: point(from, to, t).into(),
                state,
            })
        })
    }

    /// The box of the fluid in a block, at the origin, when `fluids` names it.
    fn fluid_box(
        &self,
        blocks: &dyn BlockReader,
        [x, y, z]: [i32; 3],
        state: u32,
        fluids: Fluids,
    ) -> Option<Aabb> {
        let fluid = self.traits_of(Some(state)).fluid?;
        let named = match fluids {
            Fluids::None => false,
            Fluids::Sources => fluid.amount == 8 && !fluid.falling,
            Fluids::Any => true,
        };
        if !named {
            return None;
        }
        // Full below more of the same fluid.
        let above = self
            .traits_of(blocks.block(x, y.saturating_add(1), z))
            .fluid;
        let height = fluid.height(above.is_some_and(|a| a.lava == fluid.lava));
        Some(Aabb {
            min: [0.0; 3].into(),
            max: [1.0, height, 1.0].into(),
        })
    }

    /// Whether the surface of water in a block that `body` touches is above its feet.
    pub(super) fn water_reaches(&self, blocks: &dyn BlockReader, body: Aabb) -> bool {
        let body = body.shrunk(0.001);
        let water = |x, y, z| {
            let fluid = self.traits_of(blocks.block(x, y, z)).fluid;
            fluid.filter(|f| !f.lava)
        };
        let [low, high] = [body.min, body.max].map(<[f64; 3]>::from);
        let range = |a: usize| {
            let lo = low.get(a).copied().map_or(0, floor);
            let hi = high.get(a).copied().map_or(0, floor);
            lo..=hi.min(lo.saturating_add(4))
        };
        range(0).any(|x| {
            range(1).any(|y| {
                range(2).any(|z| {
                    water(x, y, z).is_some_and(|f| {
                        let surface = f.height(water(x, y + 1, z).is_some());
                        f64::from(y) + surface >= body.min.y
                    })
                })
            })
        })
    }
}
