//! The difficulty of a world.

/// The world difficulty.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum Difficulty {
    /// No hunger loss, mobs deal no damage.
    Peaceful,
    /// Reduced damage. Vanilla's default.
    #[default]
    Easy,
    /// The reference numbers.
    Normal,
    /// Increased damage, starvation kills.
    Hard,
}

impl Difficulty {
    /// Every difficulty, in the order of vanilla's IDs.
    pub const ALL: [Self; 4] = [Self::Peaceful, Self::Easy, Self::Normal, Self::Hard];

    /// The name that vanilla's config, command and `level.dat` use.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Peaceful => "peaceful",
            Self::Easy => "easy",
            Self::Normal => "normal",
            Self::Hard => "hard",
        }
    }

    /// The difficulty with this name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|d| d.name() == name)
    }
}
