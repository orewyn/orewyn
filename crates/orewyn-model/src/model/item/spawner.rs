//! The saved settings of a monster spawner, under vanilla's keys.

/// Writing what a spawner holds.
pub trait SpawnerFormat {
    /// The block entity after a spawn egg of `kind` was used on it.
    fn with_spawner_mob(&self, nbt: &[u8], kind: &str) -> Vec<u8>;
}
