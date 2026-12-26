//! The limits of what plugins ask of worlds.

/// Limits of the bus, of the world count and of the entities of a plugin.
#[derive(Debug, Clone, Copy)]
pub struct WorldLimits {
    /// Most worlds, persistent and temporary.
    pub max_worlds: usize,
    /// Largest bus payload in bytes.
    pub bus_payload: usize,
    /// Most bus messages that one copy sends in one tick.
    pub bus_per_tick: u32,
    /// Most entities of one plugin, over all worlds.
    pub entities: usize,
}
