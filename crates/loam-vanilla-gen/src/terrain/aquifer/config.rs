//! `Aquifer.Config` read from the `aquifers` object of the noise settings.

use super::noise_based::Config;
use crate::data::DataError;
use crate::density::compile;
use crate::state::RandomState;

impl Config {
    /// Compiles the six density functions of `aquifers` (the noise settings key).
    ///
    /// # Errors
    /// When a function is missing or cannot be compiled.
    pub fn from_json(state: &RandomState, aquifers: &serde_json::Value) -> Result<Self, DataError> {
        let get = |key: &str| {
            let v = aquifers
                .get(key)
                .ok_or_else(|| DataError::invalid(format!("aquifers: missing `{key}`")))?;
            compile(state, v)
        };
        Ok(Self {
            barrier: get("barrier")?,
            fluid_level_floodedness: get("fluid_level_floodedness")?,
            fluid_level_spread: get("fluid_level_spread")?,
            lava: get("lava")?,
            exclusion: get("exclusion")?,
            surface_level: get("surface_level")?,
        })
    }
}
