//! The row of one world in the directory.

use orewyn_contracts::contracts::Handle;

/// One world in the directory.
#[derive(Debug, Clone)]
pub struct WorldRow {
    /// Where a player appears.
    pub spawn: (f64, f64, f64),
    /// Whether the config made it (it lives as long as the instance).
    pub persistent: bool,
    /// Players in it.
    pub players: u32,
    /// Its handle.
    pub handle: Handle,
    /// Whether it is a copy of a template.
    pub copy: bool,
    /// Whether it is a saved world.
    pub saved: bool,
    /// The seed of its providers, which seeds the loot rolls of plugins.
    pub seed: i64,
}
