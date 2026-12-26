//! Vanilla's noise: gradient (Perlin) noise, stacks of octaves, normal noise and
//! the blended terrain noise. These follow the `synth` package of 26.4.1, which
//! computes in `f32` and has a batch path over a volume.

mod gradient;
mod normal;
mod perlin;
mod simplex;
mod stack;

#[cfg(test)]
mod tests;

pub use normal::{NormalNoise, Normalization};
pub use perlin::PerlinNoise;
pub use simplex::SimplexNoise;

pub use stack::NoiseStack;

/// `net.minecraft.world.level.levelgen.synth.Noise`.
pub trait Noise: Send + Sync {
    /// The noise value at a point in the XZ plane.
    fn get2(&self, x: f64, y: f64) -> f32;

    /// The noise value at a point.
    fn get3(&self, x: f64, y: f64, z: f64) -> f32;
}
