//! The turn of a test about the Y axis.

/// How a structure is turned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum TestRotation {
    /// Not turned.
    #[default]
    None,
    /// A quarter turn clockwise.
    Clockwise90,
    /// A half turn.
    Half,
    /// A quarter turn counterclockwise.
    Counterclockwise90,
}

impl TestRotation {
    const ALL: [Self; 4] = [
        Self::None,
        Self::Clockwise90,
        Self::Half,
        Self::Counterclockwise90,
    ];

    /// This turn followed by `next`.
    #[must_use]
    pub fn then(self, next: Self) -> Self {
        Self::ALL[(self as usize + next as usize) % 4]
    }

    /// The turn that undoes this one.
    #[must_use]
    pub fn inverse(self) -> Self {
        Self::ALL[(4 - self as usize) % 4]
    }

    /// The width, height and depth of a box of `size` that is turned.
    #[must_use]
    pub const fn size(self, [x, y, z]: [i32; 3]) -> [i32; 3] {
        match self {
            Self::None | Self::Half => [x, y, z],
            Self::Clockwise90 | Self::Counterclockwise90 => [z, y, x],
        }
    }

    /// The name in the block entity.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Clockwise90 => "clockwise_90",
            Self::Half => "180",
            Self::Counterclockwise90 => "counterclockwise_90",
        }
    }
}
