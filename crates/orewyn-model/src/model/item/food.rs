//! What an item gives when eaten.

use serde::{Deserialize, Serialize};

/// The `food` component.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Food {
    /// The hunger points it restores.
    pub nutrition: u32,
    /// The saturation it restores.
    pub saturation: f32,
    /// Whether a player who is not hungry can eat it.
    pub always_eat: bool,
}
