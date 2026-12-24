//! The mob categories and their numbers, as `MobCategory` has them.

/// Blocks around a player within which no mob despawns.
pub(super) const NO_DESPAWN_DISTANCE: u16 = 32;

/// What a mob counts as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    /// Hostile mobs.
    Monster,
    /// Animals.
    Creature,
    /// Bats.
    Ambient,
    /// Axolotls.
    Axolotls,
    /// Glow squids.
    UndergroundWaterCreature,
    /// Squids, dolphins and nautiluses.
    WaterCreature,
    /// Fish.
    WaterAmbient,
}

impl Category {
    /// Every category, in the order in which the cycle tries them.
    pub const ALL: [Self; 7] = [
        Self::Monster,
        Self::Creature,
        Self::Ambient,
        Self::Axolotls,
        Self::UndergroundWaterCreature,
        Self::WaterCreature,
        Self::WaterAmbient,
    ];

    /// The name in the data.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Monster => "monster",
            Self::Creature => "creature",
            Self::Ambient => "ambient",
            Self::Axolotls => "axolotls",
            Self::UndergroundWaterCreature => "underground_water_creature",
            Self::WaterCreature => "water_creature",
            Self::WaterAmbient => "water_ambient",
        }
    }

    /// The category of a name.
    #[must_use]
    pub fn by_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.name() == name)
    }

    /// The most mobs of this category for 17 by 17 chunks, and near one player.
    #[must_use]
    pub const fn max(self) -> usize {
        match self {
            Self::Monster => 70,
            Self::Creature => 10,
            Self::Ambient => 15,
            Self::WaterAmbient => 20,
            Self::Axolotls | Self::UndergroundWaterCreature | Self::WaterCreature => 5,
        }
    }

    /// Whether it is no enemy.
    #[must_use]
    pub const fn friendly(self) -> bool {
        !matches!(self, Self::Monster)
    }

    /// Whether it spawns only every 400 ticks, as animals do.
    #[must_use]
    pub const fn persistent(self) -> bool {
        matches!(self, Self::Creature)
    }

    /// Blocks from the nearest player past which a mob despawns at once.
    #[must_use]
    pub const fn despawn_distance(self) -> u16 {
        match self {
            Self::WaterAmbient => 64,
            _ => 128,
        }
    }
}
