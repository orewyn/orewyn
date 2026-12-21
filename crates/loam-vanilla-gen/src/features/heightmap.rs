//! The six heightmap types and their predicates.

use super::registry::{State, StateRegistry, flag};
use super::tags::Tags;

/// `Heightmap.Types`.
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

    /// Whether the two types that world generation keeps up to date as blocks change.
    #[must_use]
    pub fn is_worldgen(self) -> bool {
        matches!(self, Self::WorldSurfaceWg | Self::OceanFloorWg)
    }
}

/// The `isOpaque` predicate of each type, as a table over all states.
pub struct HeightPredicates {
    tables: [Vec<bool>; 6],
}

impl HeightPredicates {
    /// Builds the tables for every state.
    #[must_use]
    pub fn new(registry: &StateRegistry, tags: &Tags) -> Self {
        let make = |f: &dyn Fn(State) -> bool| -> Vec<bool> {
            (0..registry.len() as u32).map(f).collect()
        };
        let motion = |s: State| tags.contains("blocks_motion_in_heightmap", registry.name(s));
        let motion_no_leaves =
            |s: State| tags.contains("blocks_motion_in_heightmap_no_leaves", registry.name(s));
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
