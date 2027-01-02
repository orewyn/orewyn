//! One leash as plugins read it.

/// One end of a leash as the last tick left it.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenLeashEnd {
    /// The UUID, as a number.
    pub uuid: u128,
    /// Without `minecraft:`.
    pub kind: &'static str,
    /// Its feet.
    pub position: [f64; 3],
    /// In blocks per tick.
    pub velocity: [f64; 3],
    /// In degrees.
    pub yaw: f32,
    /// How wide its box is.
    pub width: f32,
    /// How tall its box is.
    pub height: f32,
}

/// One leash as the last tick left it.
#[derive(Debug, Clone, PartialEq)]
pub struct SeenLeash {
    /// The mob or boat that hangs on it.
    pub held: SeenLeashEnd,
    /// Who holds it.
    pub holder: SeenLeashEnd,
}
