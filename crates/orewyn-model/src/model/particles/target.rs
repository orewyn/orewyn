//! Where a travelling vibration goes.

/// Where a travelling vibration goes.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum VibrationTarget {
    /// A block.
    Block([i32; 3]),
    /// An entity that the kernel holds, and how far above its feet.
    Entity {
        /// The kernel's ID of it.
        id: u64,
        /// Its ears.
        y_offset: f32,
    },
    /// An entity or a player by its UUID, which the kernel resolves before it shows.
    Uuid {
        /// The UUID.
        uuid: u128,
        /// Its ears.
        y_offset: f32,
    },
}
