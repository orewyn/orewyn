//! A noise made from a seed and a parameters object.

use serde_json::Value;

use crate::vanilla::worldgen::{
    data::DataError,
    noise::{Noise, NoiseStack},
    random::LegacyRandom,
    state,
};

/// A noise made from a seed and a parameters object.
pub struct SeededNoise {
    noise: NoiseStack,
}

impl SeededNoise {
    pub(super) fn new(seed: i64, parameters: &Value) -> Result<Self, DataError> {
        let params = state::noise_parameters(parameters, "state provider")?;
        Ok(Self {
            noise: params.create(&mut LegacyRandom::new(seed)),
        })
    }

    /// The noise at a block position times `scale`.
    pub(super) fn at(&self, pos: [i32; 3], scale: f32) -> f32 {
        let s = f64::from(scale);
        self.noise.get3(
            f64::from(pos[0]) * s,
            f64::from(pos[1]) * s,
            f64::from(pos[2]) * s,
        )
    }
}
