//! `Aquifer.Config` read from the `aquifers` object of the noise settings.

use super::noise_based::Config;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::density::compile_all;
use crate::vanilla::worldgen::state::RandomState;

impl Config {
    /// Compiles the six density functions of `aquifers` (the noise settings key) into one
    /// graph.
    ///
    /// # Errors
    /// When a function is missing or cannot be compiled.
    pub fn from_json(state: &RandomState, aquifers: &serde_json::Value) -> Result<Self, DataError> {
        let get = |key: &str| {
            aquifers
                .get(key)
                .ok_or_else(|| DataError::invalid(format!("aquifers: missing `{key}`")))
        };
        let [
            barrier,
            fluid_level_floodedness,
            fluid_level_spread,
            lava,
            exclusion,
            surface_level,
        ] = compile_all(
            state,
            [
                get("barrier")?,
                get("fluid_level_floodedness")?,
                get("fluid_level_spread")?,
                get("lava")?,
                get("exclusion")?,
                get("surface_level")?,
            ],
        )?;
        Ok(Self {
            barrier,
            fluid_level_floodedness,
            fluid_level_spread,
            lava,
            exclusion,
            surface_level,
        })
    }
}
