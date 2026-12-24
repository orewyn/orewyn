//! The climate search for the world spawn, on the state of one generator.

use super::generator::TerrainGenerator;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::spawn::{find_spawn_position, parse_spawn_targets};

impl TerrainGenerator {
    /// `NoiseSpawnFinder.findSpawnPosition`: the block X and Z whose climate is closest to the
    /// `spawn_target` of the noise settings.
    ///
    /// # Errors
    /// When a target of the settings is malformed.
    pub fn spawn_search(&self) -> Result<(i32, i32), DataError> {
        let targets = parse_spawn_targets(&self.state, &self.settings.spawn_target)?;
        Ok(find_spawn_position(&targets))
    }
}
