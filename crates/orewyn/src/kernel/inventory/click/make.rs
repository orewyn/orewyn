//! What the station of a screen makes of its inputs.

/// How a grid makes its output.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Make {
    /// A crafting grid this wide, 2 or 3.
    Craft(usize),
    /// A stonecutter, with the chosen recipe.
    Cut(Option<u16>),
    /// A cartography table.
    Chart,
    /// A smithing table.
    Smith,
}

impl Make {
    /// How many slots it takes from.
    pub(crate) const fn inputs(self) -> usize {
        match self {
            Self::Craft(width) => width * width,
            Self::Cut(_) => 1,
            Self::Chart => 2,
            Self::Smith => 3,
        }
    }
}
