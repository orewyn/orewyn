//! Section and region key types
//! ([ADR-0056](../../docs/adr/ADR-0056-sections-and-footprints.md)).

use serde::{Deserialize, Serialize};

/// Blocks along one side of a section: 8 chunks of 16.
pub const SECTION_BLOCKS: f64 = 128.0;

/// 8 × 8 chunks of one world, by section coordinates. Orders by x, then z.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Section {
    /// Section x.
    pub x: i32,
    /// Section z.
    pub z: i32,
}

impl Section {
    /// The section that holds a block position. Values beyond the range of
    /// the section type clamp to its edge.
    #[must_use]
    pub fn of_block(x: f64, z: f64) -> Self {
        Self {
            x: coord(x),
            z: coord(z),
        }
    }

    /// Sections apart in the larger of the two axes.
    #[must_use]
    pub fn distance(self, other: Self) -> u32 {
        self.x.abs_diff(other.x).max(self.z.abs_diff(other.z))
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "the value is clamped to the range of i32 first"
)]
fn coord(v: f64) -> i32 {
    (v / SECTION_BLOCKS)
        .floor()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

/// A stable 64-bit ID of a region in its world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct RegionKey(pub u64);

impl std::fmt::Display for RegionKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}
