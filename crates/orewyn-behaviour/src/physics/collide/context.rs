//! The shapes that depend on who asks: powder snow and scaffolding.

use std::borrow::Cow;

use orewyn_shared::world::physics::Aabb;

use crate::vanilla::physics::VanillaPhysics;
use crate::vanilla::physics::block::Kind;

/// Who asks: what decides the shape of powder snow and of scaffolding.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Who {
    /// The height of the feet.
    pub bottom: f64,
    pub descending: bool,
    pub fall: f64,
}

/// A box within a block, in sixteenths.
fn cube([x, y, z]: [f64; 3], size: [f64; 3]) -> Aabb {
    let min = [x / 16.0, y / 16.0, z / 16.0];
    let [dx, dy, dz] = size;
    let [x, y, z] = min;
    Aabb {
        min,
        max: [x + dx / 16.0, y + dy / 16.0, z + dz / 16.0],
    }
}

fn whole(height: f64) -> Aabb {
    cube([0.0; 3], [16.0, height, 16.0])
}

impl VanillaPhysics {
    /// The boxes of a state at the origin, as `who` finds them; `None` for
    /// nobody in particular.
    pub(super) fn shape_for(&self, state: u32, y: i32, who: Option<Who>) -> Cow<'_, [Aabb]> {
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
            _ => Cow::Borrowed(self.shape(state)),
        }
    }
}
