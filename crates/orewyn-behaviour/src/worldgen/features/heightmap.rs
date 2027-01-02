//! The six heightmap types and their predicates.

use super::Tags;
use super::registry::{State, StateRegistry, flag};
use crate::vanilla::worldgen::math::java;

/// The kinds of heightmap.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Heightmap {
    /// `WORLD_SURFACE_WG`.
    WorldSurfaceWg,
    /// `WORLD_SURFACE`.
    WorldSurface,
    /// `OCEAN_FLOOR_WG`.
    OceanFloorWg,
    /// `OCEAN_FLOOR`.
    OceanFloor,
    /// `MOTION_BLOCKING`.
    MotionBlocking,
    /// `MOTION_BLOCKING_NO_LEAVES`.
    MotionBlockingNoLeaves,
}

impl Heightmap {
    /// The type of a data file's name.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Some(match name {
            "WORLD_SURFACE_WG" => Self::WorldSurfaceWg,
            "WORLD_SURFACE" => Self::WorldSurface,
            "OCEAN_FLOOR_WG" => Self::OceanFloorWg,
            "OCEAN_FLOOR" => Self::OceanFloor,
            "MOTION_BLOCKING" => Self::MotionBlocking,
            "MOTION_BLOCKING_NO_LEAVES" => Self::MotionBlockingNoLeaves,
            _ => return None,
        })
    }

    /// The index of the type, for arrays.
    #[must_use]
    pub fn index(self) -> usize {
        self as usize
    }
}

/// What each type counts as opaque, as a table over all states.
pub struct HeightPredicates {
    tables: [Vec<bool>; 6],
}

impl HeightPredicates {
    /// Builds the tables for every state.
    #[must_use]
    pub fn new(registry: &StateRegistry, tags: &Tags) -> Self {
        // Every block has one answer for all of its states, so each is looked up once.
        let blocking = |tag: &str| {
            let tag = tags.get(tag);
            let mut answers = Vec::<Option<bool>>::new();
            (0..java::count(registry.len()).cast_unsigned())
                .map(|s| {
                    let block = registry.block_index(s) as usize;
                    if block >= answers.len() {
                        answers.resize(block + 1, None);
                    }
                    *answers[block]
                        .get_or_insert_with(|| tag.is_some_and(|t| t.contains(registry.name(s))))
                })
                .collect::<Vec<_>>()
        };
        let motion_blocks = blocking("blocks_motion_in_heightmap");
        let no_leaves_blocks = blocking("blocks_motion_in_heightmap_no_leaves");
        let make = |f: &dyn Fn(State) -> bool| -> Vec<bool> {
            (0..java::count(registry.len()).cast_unsigned())
                .map(f)
                .collect()
        };
        let motion = |s: State| motion_blocks[s as usize];
        let motion_no_leaves = |s: State| no_leaves_blocks[s as usize];
        let fluid = |s: State| registry.has(s, flag::FLUID);
        Self {
            tables: [
                make(&|s| !registry.has(s, flag::AIR)),
                make(&|s| !registry.has(s, flag::AIR)),
                make(&motion),
                make(&motion),
                make(&|s| motion(s) || fluid(s)),
                make(&|s| motion_no_leaves(s) || fluid(s)),
            ],
        }
    }

    /// Whether a state counts for the heightmap.
    #[must_use]
    pub fn opaque(&self, map: Heightmap, state: State) -> bool {
        self.tables[map.index()][state as usize]
    }
}
