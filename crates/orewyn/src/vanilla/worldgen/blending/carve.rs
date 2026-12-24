//! What blending does to carvers, and the distances of blending.

use super::blender::Blender;
use super::data::BlendingData;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::noise::Noise;

impl Blender {
    /// Whether a carver may carve the block at `(x, z)` of the chunk (0 to 15) and height
    /// `y`: vanilla keeps only what is within 4 blocks of an old chunk next to it, so that
    /// no cave opens into the side of one. `None` when no chunk next to it is old.
    #[must_use]
    pub fn carve_filter(&self) -> Option<impl Fn(i32, i32, i32) -> bool + '_> {
        (!self.sides.is_empty()).then_some({
            move |x: i32, y: i32, z: i32| {
                let at = |v: i32| f64::from(v);
                let shift =
                    |a: i32, b: i32, c: i32| f64::from(self.shift.get3(at(a), at(b), at(c)) * 4.0);
                let point = [
                    at(x) + 0.5 + shift(x, y, z),
                    at(y) + 0.5 + shift(y, z, x),
                    at(z) + 0.5 + shift(z, x, y),
                ];
                self.sides
                    .iter()
                    .any(|((dx, dz), data)| distance_to_chunk(point, (*dx, *dz), data) < 4.0)
            }
        })
    }
}

/// The distance from a point of the chunk to the old terrain of the chunk `(dx, dz)` away.
fn distance_to_chunk([x, y, z]: [f64; 3], (dx, dz): (i32, i32), data: &BlendingData) -> f64 {
    let y_radius = f64::from((data.max_section - data.min_section) * 16) / 2.0;
    let center_y = f64::from(data.min_section * 16) + y_radius;
    let outside = |v: f64, radius: f64| f64::max(0.0, v.abs() - radius);
    let (x, y, z) = (
        outside(x - 8.0 - f64::from(dx * 16), 8.0),
        outside(y - center_y, y_radius),
        outside(z - 8.0 - f64::from(dz * 16), 8.0),
    );
    (x * x + y * y + z * z).sqrt()
}

/// `Mth.length` of two ints, which takes them as floats.
pub(super) fn length2(x: i32, z: i32) -> f32 {
    let (x, z) = (java::i2f(x), java::i2f(z));
    java::d2f(f64::from(x * x + z * z).sqrt())
}

pub(super) fn length3(x: i32, y: i32, z: i32) -> f32 {
    let (x, y, z) = (java::i2f(x), java::i2f(y), java::i2f(z));
    java::d2f(f64::from(x * x + y * y + z * z).sqrt())
}
