//! What an item gives when eaten.

/// What an item gives when eaten.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Food {
    /// The hunger points it restores.
    pub nutrition: u32,
    /// The saturation it restores.
    pub saturation: f32,
    /// Whether a player who is not hungry can eat it.
    pub always_eat: bool,
}
