//! The pre-generation of worlds: which chunks a run covers, in which order, and how far it is.

use std::collections::BTreeMap;
use std::fmt::Debug;
use std::io;

use orewyn_shared::world::ChunkPos;

/// The largest radius of a run, in blocks.
pub const MAX_RADIUS: u32 = 1_000_000;

/// The rows that are worked through together. The chunks around the ones that are generated are
/// then still in memory when their turn comes.
const BAND: u64 = 16;

/// A rectangle of chunks, both corners included.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Area {
    /// The north-west corner.
    pub min: (i32, i32),
    /// The south-east corner.
    pub max: (i32, i32),
}

impl Area {
    fn width(self) -> u64 {
        u64::from(self.max.0.abs_diff(self.min.0)) + 1
    }

    fn depth(self) -> u64 {
        u64::from(self.max.1.abs_diff(self.min.1)) + 1
    }

    /// How many chunks it holds.
    #[must_use]
    pub fn count(self) -> u64 {
        self.width().saturating_mul(self.depth())
    }

    /// The chunk that is generated `index`th, `None` past the end: bands of rows from north to
    /// south, each worked through column by column from west to east.
    #[must_use]
    pub fn chunk(self, index: u64) -> Option<ChunkPos> {
        if index >= self.count() {
            return None;
        }
        let in_band = self.width().saturating_mul(BAND);
        let (band, rest) = (index / in_band, index % in_band);
        let rows = BAND.min(self.depth() - band * BAND);
        let offset = |from: i32, by: u64| from.checked_add_unsigned(u32::try_from(by).ok()?);
        Some(ChunkPos {
            x: offset(self.min.0, rest / rows)?,
            z: offset(self.min.1, band * BAND + rest % rows)?,
        })
    }
}

/// One run of one world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Run {
    /// The chunks that it covers.
    pub area: Area,
    /// How many of them, in order, storage holds.
    pub saved: u64,
    /// Whether an admin paused it.
    pub paused: bool,
}

/// Keeps the runs over a restart, by world.
pub trait SavedRuns: Debug + Send + Sync {
    /// The saved runs.
    ///
    /// # Errors
    ///
    /// The file exists and cannot be read.
    fn read(&self) -> io::Result<BTreeMap<String, Run>>;

    /// Keeps the runs.
    ///
    /// # Errors
    ///
    /// The file cannot be written.
    fn write(&self, runs: &BTreeMap<String, Run>) -> io::Result<()>;
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn every_chunk_of_an_area_comes_once() {
        let area = Area {
            min: (-3, -20),
            max: (4, 14),
        };
        let all: BTreeSet<(i32, i32)> = (0..area.count())
            .filter_map(|i| area.chunk(i))
            .map(|c| (c.x, c.z))
            .collect();
        assert_eq!(all.len() as u64, area.count());
        assert_eq!(area.count(), 8 * 35);
        assert!(
            all.iter()
                .all(|&(x, z)| (-3..=4).contains(&x) && (-20..=14).contains(&z))
        );
        assert_eq!(area.chunk(area.count()), None);
    }
}
