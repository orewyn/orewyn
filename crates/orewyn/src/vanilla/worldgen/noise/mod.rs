//! Vanilla's noise: gradient (Perlin) noise, stacks of octaves, normal noise and
//! the blended terrain noise. These follow the `synth` package of 26.4.1, which
//! computes in `f32` and has a batch path over a volume.

mod blended;
mod gradient;
mod legacy_nether;
mod normal;
mod perlin;
mod simplex;
mod smeared;
mod stack;
mod volume_pass;

#[cfg(test)]
mod tests;

pub use blended::{FbmSet, create_fbm, create_fbm_set};
pub use gradient::GradientNoise;
pub use normal::{NormalNoise, Normalization};
pub use perlin::PerlinNoise;
pub use simplex::SimplexNoise;
pub use smeared::SmearedPerlinNoise;
pub use stack::{NoiseStack, NoiseStackBuilder};

use crate::vanilla::worldgen::volume::Volume;

/// `net.minecraft.world.level.levelgen.synth.Noise`.
pub trait Noise: Send + Sync {
    /// The noise value at a point in the XZ plane.
    fn get2(&self, x: f64, y: f64) -> f32;

    /// The noise value at a point.
    fn get3(&self, x: f64, y: f64, z: f64) -> f32;

    /// A number that no value of this noise exceeds, either side of zero.
    fn bound(&self) -> f32 {
        f32::INFINITY
    }

    /// Adds `amplitude * noise` at every point of `volume`, scaled by `xz_scale` and `y_scale`.
    /// The batch path rounds differently from [`get3`](Self::get3) in the last bit, as vanilla's does.
    fn add_to_volume(
        &self,
        buffer: &mut [f32],
        volume: &Volume,
        xz_scale: f64,
        y_scale: f64,
        amplitude: f32,
    ) {
        let mut index = 0;
        for ix in 0..volume.size_x {
            let x = f64::from(volume.block_x(ix)) * xz_scale;
            for iz in 0..volume.size_z {
                let z = f64::from(volume.block_z(iz)) * xz_scale;
                for iy in 0..volume.size_y {
                    let y = f64::from(volume.block_y(iy)) * y_scale;
                    if let Some(slot) = buffer.get_mut(index) {
                        *slot += amplitude * self.get3(x, y, z);
                    }
                    index += 1;
                }
            }
        }
    }
}
