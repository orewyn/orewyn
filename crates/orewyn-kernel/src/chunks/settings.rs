//! How a world loads its chunks.

use std::sync::Arc;

use orewyn_shared::world::{Dimension, Formats};

/// How a world loads its chunks.
#[derive(Debug, Clone)]
pub struct Settings {
    /// The vertical extent of the world.
    pub dimension: Dimension,
    /// The ID of its dimension type, such as `minecraft:the_end`.
    pub dimension_type: String,
    /// How containers are stored in chunks that the kernel makes.
    pub formats: Formats,
    /// The block state ID of air, for the chunks that the kernel makes.
    pub air: u32,
    /// The block states, for the names that plugins use.
    pub blocks: Option<Arc<orewyn_shared::world::BlockRegistry>>,
    /// The biome ID that an empty chunk has.
    pub biome: u32,
    /// The chunks around a player that it holds tickets for.
    pub view_distance: u32,
    /// Ticks that a chunk with no ticket stays loaded.
    pub unload_delay: u64,
    /// Ticks between saves; 0 saves only when chunks unload and at shutdown.
    pub save_interval: u64,
    /// Never saves: changed chunks stay in memory until the world is dropped.
    pub read_only: bool,
    /// A fire in an obsidian frame fills it with a portal.
    pub lights_portals: bool,
    /// Whether chunks are generated and lit beside the ticks. If not, each tick runs one step for
    /// every chunk that is ready and waits for it, so what a tick does depends on no clock.
    pub beside_ticks: bool,
    /// Most neighbour updates of one chain; 0 for no limit.
    pub max_chained_neighbor_updates: u32,
}
