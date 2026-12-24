//! `GradientNoise`: the permutation table, the offsets and the gradient vectors.

use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::RandomSource;

/// `GradientNoise.GRADIENT`: the 16 gradient vectors.
const GRADIENT: [[f32; 3]; 16] = [
    [1.0, 1.0, 0.0],
    [-1.0, 1.0, 0.0],
    [1.0, -1.0, 0.0],
    [-1.0, -1.0, 0.0],
    [1.0, 0.0, 1.0],
    [-1.0, 0.0, 1.0],
    [1.0, 0.0, -1.0],
    [-1.0, 0.0, -1.0],
    [0.0, 1.0, 1.0],
    [0.0, -1.0, 1.0],
    [0.0, 1.0, -1.0],
    [0.0, -1.0, -1.0],
    [1.0, 1.0, 0.0],
    [0.0, -1.0, 1.0],
    [-1.0, 1.0, 0.0],
    [0.0, -1.0, -1.0],
];

/// The state that Perlin and simplex noise share.
#[derive(Clone, Debug)]
pub struct GradientNoise {
    perms: [u8; 256],
    /// The random offset of the noise origin on X, Y and Z.
    pub(super) offset: [f64; 3],
}

impl GradientNoise {
    /// `new GradientNoise(random)`: offsets scaled by 256.
    pub fn new<R: RandomSource>(random: &mut R) -> Self {
        Self::with_offset_scale(random, 256.0)
    }

    /// `new GradientNoise(random, noiseOffsetScale)`.
    pub fn with_offset_scale<R: RandomSource>(random: &mut R, scale: f64) -> Self {
        let offset = [
            random.next_double() * scale,
            random.next_double() * scale,
            random.next_double() * scale,
        ];
        let mut perms = [0u8; 256];
        for (i, p) in perms.iter_mut().enumerate() {
            *p = java::low_byte(i);
        }
        for i in 0..256usize {
            let at = java::index(random.next_int_bounded(256 - java::count(i)));
            perms.swap(i, i + at);
        }
        Self { perms, offset }
    }

    /// `permute(x)`: the table entry of `x & 255`.
    pub(super) fn permute(&self, x: i32) -> i32 {
        i32::from(self.perms[java::index(x & 0xFF)])
    }

    /// `GRADIENT[index]`.
    pub(super) fn gradient(index: i32) -> [f32; 3] {
        GRADIENT[java::index(index)]
    }

    /// `permuteToGrad(x)`: the gradient vector for `x`.
    pub(super) fn permute_to_grad(&self, x: i32) -> [f32; 3] {
        GRADIENT[java::index(self.permute(x) & 15)]
    }

    /// `gradDot(hash, x, y, z)` on floats.
    pub(super) fn grad_dot(hash: i32, x: f32, y: f32, z: f32) -> f32 {
        let g = GRADIENT[java::index(hash & 15)];
        g[0] * x + g[1] * y + g[2] * z
    }

    /// `wrap(x)`: keeps large coordinates exact by wrapping them every 2^25 blocks.
    pub(super) fn wrap(x: f64) -> f64 {
        const HALF_ROUND_OFF: f64 = 16_777_216.0_f64.next_down();
        if (-HALF_ROUND_OFF..HALF_ROUND_OFF).contains(&x) {
            x
        } else {
            x - (x / 3.355_443_2E7 + 0.5).floor() * 3.355_443_2E7
        }
    }
}
