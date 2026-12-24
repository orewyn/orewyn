//! A density function with its caches bound to a chunk: vanilla's `DensitySampler.Bound`.

use crate::vanilla::worldgen::density::Sampler;
use crate::vanilla::worldgen::volume::Volume;

/// Samples one density function, at a point or over a volume.
pub trait Bound {
    /// The value at a block position.
    fn sample_value(&self, x: i32, y: i32, z: i32) -> f32;

    /// The values over `volume`, in the volume's index order (vanilla's batch path).
    fn sample_volume(&self, volume: &Volume) -> Vec<f32>;
}

impl Bound for Sampler {
    fn sample_value(&self, x: i32, y: i32, z: i32) -> f32 {
        Sampler::sample_value(self, x, y, z)
    }

    fn sample_volume(&self, volume: &Volume) -> Vec<f32> {
        let mut out = vec![0.0; volume.size()];
        Sampler::sample_volume(self, &mut out, volume);
        out
    }
}
