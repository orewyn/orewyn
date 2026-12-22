//! `SmearedPerlinNoise`: Perlin noise whose Y is smeared into steps, for the terrain's blended noise.

use super::Noise;
use super::gradient::GradientNoise;
use super::perlin::PerlinNoise;
use super::volume_pass::{compute_fudge_y, sample_volume};
use crate::worldgen::math::floor;
use crate::worldgen::random::RandomSource;
use crate::worldgen::volume::Volume;

/// `SmearedPerlinNoise`.
#[derive(Clone, Debug)]
pub struct SmearedPerlinNoise {
    perlin: PerlinNoise,
    fudge_y_scale: f64,
}

impl SmearedPerlinNoise {
    /// `new SmearedPerlinNoise(random, fudgeYScale)`.
    pub fn new<R: RandomSource>(random: &mut R, fudge_y_scale: f64) -> Self {
        Self {
            perlin: PerlinNoise::new(random),
            fudge_y_scale,
        }
    }
}

impl Noise for SmearedPerlinNoise {
    fn bound(&self) -> f32 {
        // A gradient dot is at most 2 inside a cell, and the sample interpolates eight.
        2.0
    }

    fn get2(&self, x: f64, y: f64) -> f32 {
        self.perlin.get2(x, y)
    }

    fn get3(&self, ox: f64, oy: f64, oz: f64) -> f32 {
        let o = self.perlin.base().offset;
        let x = GradientNoise::wrap(ox) + o[0];
        let y = GradientNoise::wrap(oy) + o[1];
        let z = GradientNoise::wrap(oz) + o[2];
        let (fx, fy, fz) = (floor(x), floor(y), floor(z));
        let rx = (x - f64::from(fx)) as f32;
        let ry = y - f64::from(fy);
        let rz = (z - f64::from(fz)) as f32;
        let fudged = (ry - compute_fudge_y(oy, ry, self.fudge_y_scale)) as f32;
        self.perlin
            .sample_and_lerp(fx, fy, fz, rx, fudged, rz, ry as f32)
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
            self.perlin.base(),
            Some(self.fudge_y_scale),
            buffer,
            volume,
            xz_scale,
            y_scale,
            amplitude,
        );
    }
}
