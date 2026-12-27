//! A direction to look in.

/// A direction to look in, in degrees.
#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Default)]
pub struct Rotation {
    /// Around the vertical axis. 0 is south and 90 is west.
    pub yaw: f32,
    /// Up and down. -90 is straight up and 90 is straight down.
    pub pitch: f32,
}

impl Rotation {
    /// A direction.
    #[must_use]
    pub const fn new(yaw: f32, pitch: f32) -> Self {
        Self { yaw, pitch }
    }
}

impl From<[f32; 2]> for Rotation {
    fn from([yaw, pitch]: [f32; 2]) -> Self {
        Self::new(yaw, pitch)
    }
}

impl From<Rotation> for [f32; 2] {
    fn from(r: Rotation) -> Self {
        [r.yaw, r.pitch]
    }
}
