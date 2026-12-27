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

    pub(super) fn get(&self, x: f64, y: f64, z: f64) -> f32 {
        self.noise.get3(x, y, z)
    }
}
