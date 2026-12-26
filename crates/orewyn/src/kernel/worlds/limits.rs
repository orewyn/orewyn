//! The limits of what plugins ask of worlds.

/// Limits of the world count and of the entities of a plugin.
#[derive(Debug, Clone, Copy)]
pub struct WorldLimits {
    /// Most worlds, persistent and temporary.
    pub max_worlds: usize,
    /// Most entities of one plugin, over all worlds.
    pub entities: usize,
}
