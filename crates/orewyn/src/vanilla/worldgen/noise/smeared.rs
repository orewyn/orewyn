//! `SmearedPerlinNoise`: Perlin noise whose Y is smeared into steps, for the terrain's blended noise.

use super::Noise;
use super::gradient::GradientNoise;
use super::perlin::PerlinNoise;
use super::volume_pass::{compute_fudge_y, sample_volume};
use crate::vanilla::worldgen::math::floor;
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::volume::Volume;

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
        let rx = java::d2f(x - f64::from(fx));
        let ry = y - f64::from(fy);
        let rz = java::d2f(z - f64::from(fz));
        let fudged = java::d2f(ry - compute_fudge_y(oy, ry, self.fudge_y_scale));
        self.perlin
            .sample_and_lerp(fx, fy, fz, rx, fudged, rz, java::d2f(ry))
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
