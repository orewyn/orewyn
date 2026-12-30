//! What is inside the border, and the harm done outside it.

use super::{ABSOLUTE_MAX, Border};
use crate::world::Vec3;

/// Vanilla takes this off a far edge, so that a box that only touches it is inside.
const EPSILON: f64 = 1.0e-5_f32 as f64;

/// The square that the border allows.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    /// The west edge.
    pub min_x: f64,
    /// The north edge.
    pub min_z: f64,
    /// The east edge.
    pub max_x: f64,
    /// The south edge.
    pub max_z: f64,
}

impl Bounds {
    /// Whether a point is inside, or within `margin` blocks outside.
    #[must_use]
    pub fn contains(&self, x: f64, z: f64, margin: f64) -> bool {
        x >= self.min_x - margin
            && x < self.max_x + margin
            && z >= self.min_z - margin
            && z < self.max_z + margin
    }

    /// Whether a box from `(min_x, min_z)` to `(max_x, max_z)` is inside.
    #[must_use]
    pub fn contains_box(&self, min_x: f64, min_z: f64, max_x: f64, max_z: f64) -> bool {
        self.contains(min_x, min_z, 0.0) && self.contains(max_x - EPSILON, max_z - EPSILON, 0.0)
    }

    /// Whether the whole chunk is inside.
    #[must_use]
    pub fn contains_chunk(&self, chunk_x: i32, chunk_z: i32) -> bool {
        let x = f64::from(chunk_x) * 16.0;
        let z = f64::from(chunk_z) * 16.0;
        self.contains(x, z, 0.0) && self.contains(x + 15.0, z + 15.0, 0.0)
    }

    /// The nearest point inside. `y` is 0.
    #[must_use]
    pub fn clamp(&self, x: f64, z: f64) -> Vec3 {
        Vec3::new(
            x.max(self.min_x).min(self.max_x - EPSILON),
            0.0,
            z.max(self.min_z).min(self.max_z - EPSILON),
        )
    }

    /// The distance to the nearest edge. It is negative outside.
    #[must_use]
    pub fn distance(&self, x: f64, z: f64) -> f64 {
        (x - self.min_x)
            .min(self.max_x - x)
            .min(z - self.min_z)
            .min(self.max_z - z)
    }
}

impl Border {
    /// The square now. While the border moves, this is where it was a tick ago,
    /// as vanilla reads it.
    #[must_use]
    pub fn bounds(&self) -> Bounds {
        let half = self.lerp.map_or(self.size, |l| l.previous) / 2.0;
        let clamp = |v: f64| v.clamp(-ABSOLUTE_MAX, ABSOLUTE_MAX);
        Bounds {
            min_x: clamp(self.center_x - half),
            min_z: clamp(self.center_z - half),
            max_x: clamp(self.center_x + half),
            max_z: clamp(self.center_z + half),
        }
    }

    /// The damage one tick does to a player whose box is `(min_x, min_z)` to
    /// `(max_x, max_z)` and whose position is `at`, or `None`. Vanilla hurts
    /// only players, and not in a tick in which they suffocate in a block.
    #[must_use]
    pub fn damage(&self, at: Vec3, area: Bounds) -> Option<f32> {
        let bounds = self.bounds();
        if bounds.contains_box(area.min_x, area.min_z, area.max_x, area.max_z) {
            return None;
        }
        let beyond = bounds.distance(at.x, at.z) + self.safe_zone;
        if beyond >= 0.0 || self.damage_per_block <= 0.0 {
            return None;
        }
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_precision_loss,
            reason = "Java floors to an int and hurts by it as a float; the casts saturate, and `core` has no `floor`"
        )]
        // Both factors make it positive, so truncating floors it.
        let harm = ((-beyond * self.damage_per_block) as i32).max(1) as f32;
        Some(harm)
    }
}
