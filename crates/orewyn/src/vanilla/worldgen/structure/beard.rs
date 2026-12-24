//! `Beardifier`: what the pieces of nearby structures add to the terrain density.

use crate::vanilla::worldgen::math::java;
use std::rc::Rc;
use std::sync::LazyLock;

use super::data::{Adaptation, Catalog};
use super::geom::BBox;
use super::jigsaw::Junction;
use super::world::Start;

/// The reach of a beard around a piece, in blocks.
const REACH: i32 = 12;
/// The side of the kernel.
const SIDE: usize = 24;

/// `BEARD_KERNEL`, indexed `z * 576 + x * 24 + y`.
static KERNEL: LazyLock<Vec<f32>> = LazyLock::new(|| {
    let at = |i: usize| f64::from(java::count(i) - REACH);
    let mut out = Vec::with_capacity(SIDE * SIDE * SIDE);
    for z in 0..SIDE {
        for x in 0..SIDE {
            for y in 0..SIDE {
                let dy = at(y) + 0.5;
                let distance = at(x) * at(x) + dy * dy + at(z) * at(z);
                out.push(java::d2f(std::f64::consts::E.powf(-distance / 16.0)));
            }
        }
    }
    out
});

/// A piece that shapes the terrain.
#[derive(Clone, Copy, Debug)]
pub struct Rigid {
    /// The box.
    pub bbox: BBox,
    /// How it shapes.
    pub adaptation: Adaptation,
    /// The height of the ground above the box's floor.
    pub ground_level_delta: i32,
}

/// The beard of one chunk.
#[derive(Debug)]
pub struct Beardifier {
    rigids: Vec<Rigid>,
    junctions: Vec<Junction>,
    affected: BBox,
}

/// `Mth.fastInvSqrt`.
fn fast_inverse_sqrt(x: f64) -> f64 {
    let half = 0.5 * x;
    let bits = 6_910_469_410_427_058_090_i64 - (x.to_bits().cast_signed() >> 1);
    let guess = f64::from_bits(bits.cast_unsigned());
    guess * (1.5 - half * guess * guess)
}

fn bury(dx: f32, dy: f32, dz: f32) -> f32 {
    let distance = dx * dx + dy * dy + dz * dz;
    if distance >= 36.0 {
        0.0
    } else {
        1.0 - java::d2f(f64::from(distance).sqrt()) / 6.0
    }
}

/// `getBeardContribution`.
fn beard(dx: i32, dy: i32, dz: i32, to_ground: i32) -> f32 {
    let index = |d: i32| usize::try_from(d + REACH).ok().filter(|&i| i < SIDE);
    let (Some(x), Some(y), Some(z)) = (index(dx), index(dy), index(dz)) else {
        return 0.0;
    };
    let up = java::i2f(to_ground) + 0.5;
    let (fx, fz) = (java::i2f(dx), java::i2f(dz));
    let distance = fx * fx + up * up + fz * fz;
    let value = -up * java::d2f(fast_inverse_sqrt(f64::from(distance / 2.0))) / 2.0;
    value
        * KERNEL
            .get((z * SIDE + x) * SIDE + y)
            .copied()
            .unwrap_or(0.0)
}

impl Beardifier {
    /// A beard over these pieces and junctions; `None` for none.
    #[must_use]
    pub fn new(rigids: Vec<Rigid>, junctions: Vec<Junction>) -> Option<Self> {
        let points = junctions.iter().map(|j| {
            let at = [j.x, j.ground_y, j.z];
            BBox { min: at, max: at }
        });
        let affected = rigids
            .iter()
            .map(|r| r.bbox)
            .chain(points)
            .reduce(BBox::union)?
            .inflated(2 * REACH);
        Some(Self {
            rigids,
            junctions,
            affected,
        })
    }

    /// `forStructuresInChunk`: the beard of the starts that reach chunk `(cx, cz)`.
    #[must_use]
    pub fn for_chunk(
        catalog: &Catalog,
        starts: &[Rc<Start>],
        (cx, cz): (i32, i32),
    ) -> Option<Self> {
        let (x, z) = (cx * 16, cz * 16);
        let near = |v: i32, low: i32| v > low - REACH && v < low + 15 + REACH;
        let (mut rigids, mut junctions) = (Vec::new(), Vec::new());
        for start in starts {
            let adaptation = catalog
                .structures
                .get(start.structure)
                .map_or(Adaptation::None, |s| s.adaptation);
            if adaptation == Adaptation::None {
                continue;
            }
            for piece in &start.pieces {
                let bbox = piece.bounding_box();
                if !bbox.meets_chunk(cx, cz, REACH) {
                    continue;
                }
                // A coded piece is beard enough: rigid, with its floor as the ground.
                let jigsaw = piece.as_jigsaw();
                if jigsaw.is_none_or(|p| p.element.rigid) {
                    rigids.push(Rigid {
                        bbox,
                        adaptation,
                        ground_level_delta: jigsaw.map_or(0, |p| p.ground_level_delta),
                    });
                }
                junctions.extend(
                    jigsaw
                        .into_iter()
                        .flat_map(|p| &p.junctions)
                        .filter(|j| near(j.x, x) && near(j.z, z)),
                );
            }
        }
        Self::new(rigids, junctions)
    }

    /// The value added to the density at a block.
    #[must_use]
    pub fn sample(&self, x: i32, y: i32, z: i32) -> f32 {
        if !self.affected.contains([x, y, z]) {
            return 0.0;
        }
        let mut value = 0.0;
        for r in &self.rigids {
            let b = r.bbox;
            let dx = 0.max((b.min[0] - x).max(x - b.max[0]));
            let dz = 0.max((b.min[2] - z).max(z - b.max[2]));
            let ground = b.min[1] + r.ground_level_delta;
            let to_ground = y - ground;
            value += match r.adaptation {
                Adaptation::None => 0.0,
                Adaptation::Bury => bury(java::i2f(dx), java::i2f(to_ground) / 2.0, java::i2f(dz)),
                Adaptation::BeardThin => beard(dx, to_ground, dz, to_ground) * 0.8,
                Adaptation::BeardBox => {
                    let dy = 0.max((ground - y).max(y - b.max[1]));
                    beard(dx, dy, dz, to_ground) * 0.8
                }
                Adaptation::Encapsulate => {
                    let dy = 0.max((b.min[1] - y).max(y - b.max[1]));
                    bury(
                        java::i2f(dx) / 2.0,
                        java::i2f(dy) / 2.0,
                        java::i2f(dz) / 2.0,
                    ) * 0.8
                }
            };
        }
        for j in &self.junctions {
            let dy = y - j.ground_y;
            value += beard(x - j.x, dy, z - j.z, dy) * 0.4;
        }
        value
    }
}
