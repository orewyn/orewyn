//! The spawn lists of a provider, with their byte form: which mobs appear by themselves in each
//! biome and structure.

use crate::world::db::records;
use alloc::string::String;
use alloc::vec::Vec;

use crate::world::db::Wire;
use crate::world::spawning::Category;

/// Where a spawn list holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpawnPlace {
    /// The biome `namespace:name`, or every biome of the tag `#namespace:tag`.
    Biome(String),
    /// A structure, whose list replaces the biome's for its category, also when it is empty.
    Structure {
        /// The structure, `namespace:name`.
        id: String,
        /// Whether the list holds within the pieces only, not within the box around all.
        within_pieces: bool,
    },
}

/// One mob of a spawn list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedMob {
    /// The type, without `minecraft:`. An empty one holds its share and spawns nothing, so
    /// that the others of the list keep vanilla's rate beside mobs that the provider does not
    /// run.
    pub kind: String,
    /// Its share of the list.
    pub weight: u32,
    /// The least and most that appear together.
    pub group: (u32, u32),
}

/// The mobs of one category that appear by themselves in one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnList {
    /// Where it holds. Two lists of one biome and category add up.
    pub place: SpawnPlace,
    /// The cap that its mobs count towards. The creatures of a biome are also the herds of
    /// its newly generated chunks.
    pub category: Category,
    /// The mobs.
    pub mobs: Vec<ListedMob>,
}

impl Wire for Category {
    fn put(&self, out: &mut Vec<u8>) {
        String::from(self.name()).put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Self::by_name(&String::take(input)?)
    }
}

impl Wire for SpawnPlace {
    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Biome(biome) => {
                0u8.put(out);
                biome.put(out);
            }
            Self::Structure { id, within_pieces } => {
                1u8.put(out);
                id.put(out);
                within_pieces.put(out);
            }
        }
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        match u8::take(input)? {
            0 => Some(Self::Biome(Wire::take(input)?)),
            1 => Some(Self::Structure {
                id: Wire::take(input)?,
                within_pieces: Wire::take(input)?,
            }),
            _ => None,
        }
    }
}

records! {
    ListedMob { kind, weight, group }
    SpawnList { place, category, mobs }
}
