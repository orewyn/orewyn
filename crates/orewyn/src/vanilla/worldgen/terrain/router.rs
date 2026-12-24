//! The functions of the noise router that the generator samples.

use serde_json::Value;

use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::density::{Sampler, compile_all};
use crate::vanilla::worldgen::state::RandomState;

/// The compiled router functions.
pub(super) struct Router {
    /// The six climate functions, in the order of `Climate.Sampler`.
    pub(super) climate: [Sampler; 6],
    pub(super) final_density: Sampler,
    pub(super) chunk_surface_level: Sampler,
}

impl Router {
    /// One graph, so that the router's functions share continents, erosion and the rest.
    pub(super) fn compile(state: &RandomState, router: &Value) -> Result<Self, DataError> {
        let [
            temperature,
            vegetation,
            continents,
            erosion,
            depth,
            ridges,
            final_density,
            chunk_surface_level,
        ] = compile_all(
            state,
            [
                "temperature",
                "vegetation",
                "continents",
                "erosion",
                "depth",
                "ridges",
                "final_density",
                "chunk_surface_level",
            ]
            .map(|name| &router[name]),
        )?;
        Ok(Self {
            climate: [temperature, vegetation, continents, erosion, depth, ridges],
            final_density,
            chunk_surface_level,
        })
    }
}
