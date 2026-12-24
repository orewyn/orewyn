//! A sound or a block effect on its way to one client
//! ([worlds](../../../docs/design/worlds.md#sounds-and-block-effects)).

use orewyn_shared::world::behaviour::Effect;

/// What one client hears or sees at a block.
#[derive(Debug, Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WorldEffect {
    /// The block.
    pub pos: [i32; 3],
    /// Where a sound comes from.
    pub at: [f64; 3],
    /// Which one.
    pub effect: Effect,
    /// A level event that is heard everywhere.
    pub global: bool,
}
