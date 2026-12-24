//! A compiled density function: a root in a [`Graph`], with vanilla's two sample paths.
//!
//! [`Graph`]: super::graph::Graph

use std::sync::Arc;

use super::graph::Graph;
use super::node::Id;
use super::point::PointEval;
use super::volume_eval::VolumeEval;
use crate::vanilla::worldgen::volume::Volume;

/// A compiled density function. Cloning is cheap.
#[derive(Clone)]
pub struct Sampler {
    pub(super) graph: Arc<Graph>,
    pub(super) root: Id,
}

impl Sampler {
    /// Whether the value is the same at every Y of a column.
    #[must_use]
    pub fn is_flat(&self) -> bool {
        self.graph.y_free(self.root)
    }

    /// The value at a block position (vanilla's `DensitySampler.sampleValue`).
    #[must_use]
    pub fn sample_value(&self, x: i32, y: i32, z: i32) -> f32 {
        PointEval::new(&self.graph).value(self.root, x, y, z)
    }

    /// Fills `out` (laid out by `volume`) with the value at every point of the volume
    /// (`DensitySampler.sampleVolume`). Some functions round differently from the point
    /// path: noise uses the batch path, and `mul` does not skip a zero.
    ///
    /// # Panics
    /// If `out` is shorter than the volume.
    pub fn sample_volume(&self, out: &mut [f32], volume: &Volume) {
        let values = VolumeEval::new(&self.graph).get(self.root, volume);
        out[..values.len()].copy_from_slice(&values);
    }

    /// The values of several functions at one position. Functions from one [`compile_all`]
    /// compute their common parts once.
    ///
    /// [`compile_all`]: super::compile_all
    #[must_use]
    pub fn sample_values<const N: usize>(samplers: &[Self; N], x: i32, y: i32, z: i32) -> [f32; N] {
        Session::new(samplers).values(x, y, z)
    }

    /// The values of several functions over one volume, sharing as [`Self::sample_values`].
    #[must_use]
    pub fn sample_volumes<const N: usize>(samplers: &[Self; N], volume: &Volume) -> [Vec<f32>; N] {
        let mut shared = samplers.first().map(|s| VolumeEval::new(&s.graph));
        std::array::from_fn(|i| match &mut shared {
            Some(eval) if eval.is_of(&samplers[i].graph) => {
                eval.get(samplers[i].root, volume).to_vec()
            }
            _ => VolumeEval::new(&samplers[i].graph)
                .get(samplers[i].root, volume)
                .to_vec(),
        })
    }
}

/// Several functions sampled at one position after another with one evaluator. The values are
/// those of [`Sampler::sample_values`]; what a position shares with the one before (for a
/// function that does not depend on Y, the whole column) is not computed again.
pub struct Session<'a, const N: usize> {
    samplers: &'a [Sampler; N],
    shared: Option<PointEval<'a>>,
}

impl<'a, const N: usize> Session<'a, N> {
    /// A session over `samplers`.
    #[must_use]
    pub fn new(samplers: &'a [Sampler; N]) -> Self {
        let shared = samplers.first().map(|s| PointEval::new(&s.graph));
        Self { samplers, shared }
    }

    /// The value of each function at a block position.
    pub fn values(&mut self, x: i32, y: i32, z: i32) -> [f32; N] {
        let samplers = self.samplers;
        std::array::from_fn(|i| match &mut self.shared {
            Some(eval) if eval.is_of(&samplers[i].graph) => eval.value(samplers[i].root, x, y, z),
            _ => samplers[i].sample_value(x, y, z),
        })
    }
}
