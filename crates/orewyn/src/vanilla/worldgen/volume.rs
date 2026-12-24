//! `DensityVolume`: a box of sample points, and the index of each in a flat buffer.

use crate::vanilla::worldgen::math::java;

/// A grid of sample points. Index order is Y fastest, then Z, then X, as vanilla's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Volume {
    /// Points along X.
    pub size_x: usize,
    /// Points along Y.
    pub size_y: usize,
    /// Points along Z.
    pub size_z: usize,
    /// The block X of the first point.
    pub min_x: i32,
    /// The block Y of the first point.
    pub min_y: i32,
    /// The block Z of the first point.
    pub min_z: i32,
    /// Blocks between points along X.
    pub step_x: i32,
    /// Blocks between points along Y.
    pub step_y: i32,
    /// Blocks between points along Z.
    pub step_z: i32,
}

impl Volume {
    /// A volume with one block between points.
    #[must_use]
    pub fn new(size: [usize; 3], min: [i32; 3]) -> Self {
        Self {
            size_x: size[0],
            size_y: size[1],
            size_z: size[2],
            min_x: min[0],
            min_y: min[1],
            min_z: min[2],
            step_x: 1,
            step_y: 1,
            step_z: 1,
        }
    }

    /// The number of points.
    #[must_use]
    pub fn size(&self) -> usize {
        self.size_x * self.size_y * self.size_z
    }

    /// The block X of the point at index `x`.
    #[must_use]
    pub fn block_x(&self, x: usize) -> i32 {
        self.min_x
            .wrapping_add(java::count(x).wrapping_mul(self.step_x))
    }

    /// The block Y of the point at index `y`.
    #[must_use]
    pub fn block_y(&self, y: usize) -> i32 {
        self.min_y
            .wrapping_add(java::count(y).wrapping_mul(self.step_y))
    }

    /// The block Z of the point at index `z`.
    #[must_use]
    pub fn block_z(&self, z: usize) -> i32 {
        self.min_z
            .wrapping_add(java::count(z).wrapping_mul(self.step_z))
    }

    /// The buffer index of the point at `(x, y, z)`.
    #[must_use]
    pub fn index(&self, x: usize, y: usize, z: usize) -> usize {
        y + (z + x * self.size_z) * self.size_y
    }
}
