//! The shapes that depend on who asks: powder snow, scaffolding and, for a strider, lava.

use std::borrow::Cow;

use orewyn_shared::world::physics::{Aabb, BlockReader};

use crate::vanilla::physics::VanillaPhysics;
use crate::vanilla::physics::block::Kind;

/// Who asks: what decides the shape of powder snow, of scaffolding and of lava.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Who {
    /// The height of the feet.
    pub bottom: f64,
    pub descending: bool,
    pub fall: f64,
    /// Lava holds it up, as a strider.
    pub strides: bool,
}

/// A box within a block, in sixteenths.
fn cube([x, y, z]: [f64; 3], size: [f64; 3]) -> Aabb {
    let min = [x / 16.0, y / 16.0, z / 16.0];
    let [dx, dy, dz] = size;
    let [x, y, z] = min;
    Aabb {
        min: min.into(),
        max: [x + dx / 16.0, y + dy / 16.0, z + dz / 16.0].into(),
    }
}

fn whole(height: f64) -> Aabb {
    cube([0.0; 3], [16.0, height, 16.0])
}

impl VanillaPhysics {
    /// The boxes of a state at the origin, as `who` finds them; `None` for
    /// nobody in particular.
    pub(super) fn shape_for(
        &self,
        blocks: &dyn BlockReader,
        state: u32,
        [x, y, z]: [i32; 3],
        who: Option<Who>,
    ) -> Cow<'_, [Aabb]> {
        let Some(who) = who else {
            return Cow::Borrowed(self.shape(state));
        };
        // Whether the feet are above what would be `top` high in this block.
        let above = |top: f64| who.bottom > f64::from(y) + top - f64::from(1.0e-5_f32);
        match self.traits_of(Some(state)).kind {
            // A player without leather boots sinks in, but a long fall lands on it.
            Kind::PowderSnow if who.fall > 2.5 => {
                Cow::Owned(vec![whole(f64::from(0.9_f32) * 16.0)])
            }
            Kind::PowderSnow => Cow::Borrowed(&[]),
            Kind::Scaffolding { unstable } => {
                if above(1.0) && !who.descending {
                    Cow::Borrowed(self.shape(state))
                } else if unstable && above(0.0) {
                    Cow::Owned(vec![whole(2.0)])
                } else {
                    Cow::Borrowed(&[])
                }
            }
            // A strider stands in the middle of a lava source that no lava covers.
            _ if who.strides
                && above(0.5)
                && self.lava_source(Some(state))
                && !self.is_lava_at(blocks, [x, y + 1, z]) =>
            {
                Cow::Owned(vec![whole(8.0)])
            }
            _ => Cow::Borrowed(self.shape(state)),
        }
    }

    fn lava_source(&self, state: Option<u32>) -> bool {
        let fluid = self.traits_of(state).fluid;
        fluid.is_some_and(|f| f.lava && f.amount == 8 && !f.falling)
    }

    /// Whether the block at a position holds lava.
    pub(crate) fn is_lava_at(&self, blocks: &dyn BlockReader, [x, y, z]: [i32; 3]) -> bool {
        let fluid = self.traits_of(blocks.block(x, y, z)).fluid;
        fluid.is_some_and(|f| f.lava)
    }
}
