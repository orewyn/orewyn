//! `PerlinNoise`: improved Perlin noise on floats.

use super::Noise;
use super::gradient::GradientNoise;
use super::volume_pass::sample_volume;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::math::{floor, lerp3, smoothstep};
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::volume::Volume;

/// `PerlinNoise`.
#[derive(Clone, Debug)]
pub struct PerlinNoise {
    base: GradientNoise,
}

impl PerlinNoise {
    /// `new PerlinNoise(random)`.
    pub fn new<R: RandomSource>(random: &mut R) -> Self {
        Self {
            base: GradientNoise::new(random),
        }
    }

    /// The shared gradient state.
    pub(super) fn base(&self) -> &GradientNoise {
        &self.base
    }

    /// `sampleAndLerp`: the eight corner gradients of a lattice cell, blended.
    #[allow(clippy::too_many_arguments, reason = "vanilla's signature")]
    pub(super) fn sample_and_lerp(
        &self,
        x: i32,
        y: i32,
        z: i32,
        rx: f32,
        ry: f32,
        rz: f32,
        original_ry: f32,
    ) -> f32 {
        let b = &self.base;
        let x0 = b.permute(x);
        let x1 = b.permute(x.wrapping_add(1));
        let xy00 = b.permute(x0.wrapping_add(y));
        let xy01 = b.permute(x0.wrapping_add(y).wrapping_add(1));
        let xy10 = b.permute(x1.wrapping_add(y));
        let xy11 = b.permute(x1.wrapping_add(y).wrapping_add(1));
        let dot = |xy: i32, dz: i32, fx: f32, fy: f32, fz: f32| {
            GradientNoise::grad_dot(b.permute(xy.wrapping_add(z).wrapping_add(dz)), fx, fy, fz)
        };
        let d000 = dot(xy00, 0, rx, ry, rz);
        let d100 = dot(xy10, 0, rx - 1.0, ry, rz);
        let d010 = dot(xy01, 0, rx, ry - 1.0, rz);
        let d110 = dot(xy11, 0, rx - 1.0, ry - 1.0, rz);
        let d001 = dot(xy00, 1, rx, ry, rz - 1.0);
        let d101 = dot(xy10, 1, rx - 1.0, ry, rz - 1.0);
        let d011 = dot(xy01, 1, rx, ry - 1.0, rz - 1.0);
        let d111 = dot(xy11, 1, rx - 1.0, ry - 1.0, rz - 1.0);
        let (ax, ay, az) = (smoothstep(rx), smoothstep(original_ry), smoothstep(rz));
        lerp3(ax, ay, az, d000, d100, d010, d110, d001, d101, d011, d111)
    }
}

impl Noise for PerlinNoise {
    fn bound(&self) -> f32 {
        // A gradient dot is at most 2 inside a cell, and the sample interpolates eight.
        2.0
    }

    fn get2(&self, x: f64, y: f64) -> f32 {
        self.get3(GradientNoise::wrap(x), 0.0, GradientNoise::wrap(y))
    }

    fn get3(&self, x: f64, y: f64, z: f64) -> f32 {
        let o = self.base.offset;
        let x = GradientNoise::wrap(x) + o[0];
        let y = GradientNoise::wrap(y) + o[1];
        let z = GradientNoise::wrap(z) + o[2];
        let (fx, fy, fz) = (floor(x), floor(y), floor(z));
        let rx = java::d2f(x - f64::from(fx));
        let ry = java::d2f(y - f64::from(fy));
        let rz = java::d2f(z - f64::from(fz));
        self.sample_and_lerp(fx, fy, fz, rx, ry, rz, ry)
    }

    fn add_to_volume(
        &self,
        buffer: &mut [f32],
        volume: &Volume,
        xz_scale: f64,
        y_scale: f64,
        amplitude: f32,
    ) {
        sample_volume(
            &self.base, None, buffer, volume, xz_scale, y_scale, amplitude,
        );
    }
}
