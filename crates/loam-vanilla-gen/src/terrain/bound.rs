//! A density function with its caches bound to a chunk: vanilla's `DensitySampler.Bound`.

use crate::density::Sampler;
use crate::volume::Volume;

/// Samples one density function, at a point or over a volume.
pub trait Bound {
    /// The value at a block position.
    fn sample_value(&self, x: i32, y: i32, z: i32) -> f32;

    /// The values over `volume`, in the volume's index order.
    // ponytail: calls the point path for each point, which rounds like the point path and
    // not like vanilla's batch path. Upgrade path: the density thread's volume path.
    fn sample_volume(&self, volume: &Volume) -> Vec<f32> {
        let mut out = vec![0.0; volume.size()];
        for x in 0..volume.size_x {
            for z in 0..volume.size_z {
                for y in 0..volume.size_y {
                    out[volume.index(x, y, z)] =
                        self.sample_value(volume.block_x(x), volume.block_y(y), volume.block_z(z));
                }
            }
        }
        out
    }
}

impl Bound for Sampler {
    fn sample_value(&self, x: i32, y: i32, z: i32) -> f32 {
        Sampler::sample_value(self, x, y, z)
    }
}
