//! How a body that swims moves in water.

/// The swimming of a type of mob in water, as its `travelInWater` of vanilla. Out of water it
/// falls and walks like anything else.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Swim {
    /// The push that one unit of input gives in a tick. `None` is the walking speed of its
    /// drive.
    pub push: Option<f32>,
    /// It sinks slowly when nothing holds it up.
    pub sinks: bool,
    /// The currents of water push it.
    pub drifted: bool,
}

impl Swim {
    /// A fish, and what swims as one.
    pub const FISH: Self = Self {
        push: Some(0.01),
        sinks: true,
        drifted: false,
    };
}
