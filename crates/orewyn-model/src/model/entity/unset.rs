//! The default that replaces a value of an entity that is gone.

use super::{MetadataValue, VariantRegistry};

/// The dye that a collar has: red.
const COLLAR: i32 = 14;
/// The colour of a shulker that was not dyed.
const UNDYED: i8 = 16;
/// The byte of a snow golem that wears its pumpkin.
const PUMPKIN: i8 = 16;

impl MetadataValue {
    /// What tells a client that the value at `index` of an entity of the type `kind`,
    /// without `minecraft:`, is gone: the default of vanilla 26.4.1. `None` for a value
    /// that no stored look or name becomes.
    ///
    /// `ponytail:` the defaults that differ by type, held in the source like the table of
    /// looks; upgrade path: a report of `cargo xtask extract-data`.
    #[must_use]
    pub fn unset(&self, kind: &str, index: u8) -> Option<Self> {
        Some(match self {
            Self::Byte(_) => Self::Byte(match (kind, index) {
                ("shulker", 18) => UNDYED,
                ("snow_golem", 16) => PUMPKIN,
                _ => 0,
            }),
            Self::Int(_) => Self::Int(match (kind, index) {
                // A cube of the smallest size, and a medium salmon.
                ("slime" | "magma_cube" | "sulfur_cube", 18) | ("salmon", 17) => 1,
                ("wolf", 21) | ("cat", 23) => COLLAR,
                _ => 0,
            }),
            // A goat has both horns.
            Self::Bool(_) => Self::Bool(matches!((kind, index), ("goat", 19 | 20))),
            Self::OptionalText(_) => Self::NoText,
            Self::OptionalBlockState(_) => Self::OptionalBlockState(0),
            Self::WeatheringCopperState(_) => Self::WeatheringCopperState(0),
            Self::Variant(registry, _) => Self::Variant(*registry, registry.default_name().into()),
            // A plains villager of no profession.
            Self::Villager { .. } => Self::Villager {
                kind: 2,
                profession: 0,
                level: 1,
            },
            _ => return None,
        })
    }
}

impl VariantRegistry {
    /// The entry that an entity has when it was given none.
    fn default_name(self) -> &'static str {
        match self {
            Self::Cat => "black",
            Self::Wolf => "pale",
            Self::Chicken | Self::Cow | Self::Frog | Self::Pig | Self::ZombieNautilus => {
                "temperate"
            }
        }
    }
}
