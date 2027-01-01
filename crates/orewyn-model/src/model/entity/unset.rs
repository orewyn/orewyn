//! The default that replaces a value of an entity that is gone.

use super::{Metadata, MetadataValue, VariantRegistry};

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
            Self::Bool(_) => Self::Bool(matches!(
                (kind, index),
                ("goat", 19 | 20) | ("end_crystal", 9)
            )),
            Self::OptionalPos(_) => Self::OptionalPos(None),
            Self::Item(_) => Self::NoItem,
            // The limbs of an armour stand that has no pose.
            Self::Rotations(_) => Self::Rotations(match (kind, index) {
                ("armor_stand", 18) => [-10.0, 0.0, -10.0],
                ("armor_stand", 19) => [-15.0, 0.0, 10.0],
                ("armor_stand", 20) => [-1.0, 0.0, -1.0],
                ("armor_stand", 21) => [1.0, 0.0, 1.0],
                _ => [0.0; 3],
            }),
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

/// What clients that saw `before` of an entity of the type `kind` are told so that they see
/// `after`: what changed, and the default of what is gone.
#[must_use]
pub fn changed_looks(kind: &str, before: &[Metadata], after: Vec<Metadata>) -> Vec<Metadata> {
    let gone = before.iter().filter(|b| !after.iter().any(|a| a.0 == b.0));
    let mut told: Vec<Metadata> = gone
        .filter_map(|(index, value)| Some((*index, value.unset(kind, *index)?)))
        .collect();
    told.extend(after.into_iter().filter(|a| !before.contains(a)));
    told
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
