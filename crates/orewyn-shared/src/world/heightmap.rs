//! Heightmaps: the first free block above each column, for the six vanilla types.

use alloc::sync::Arc;

use crate::world::bits::{BitStorage, pack};
use crate::world::error::WorldError;
use crate::world::palette::ceil_log2;
use crate::world::prelude::*;

/// The six vanilla heightmap types.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[repr(u8)]
pub enum HeightmapKind {
    /// The surface during generation, plants included.
    WorldSurfaceWg = 0,
    /// The highest block that is not air.
    WorldSurface = 1,
    /// The sea floor during generation.
    OceanFloorWg = 2,
    /// The highest block that blocks movement, under water.
    OceanFloor = 3,
    /// The highest block that blocks motion or holds a fluid.
    MotionBlocking = 4,
    /// Like `MotionBlocking`, without leaves.
    MotionBlockingNoLeaves = 5,
}

impl HeightmapKind {
    /// Every kind, in number order.
    pub const ALL: [Self; 6] = [
        Self::WorldSurfaceWg,
        Self::WorldSurface,
        Self::OceanFloorWg,
        Self::OceanFloor,
        Self::MotionBlocking,
        Self::MotionBlockingNoLeaves,
    ];

    /// The name in chunk NBT.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::WorldSurfaceWg => "WORLD_SURFACE_WG",
            Self::WorldSurface => "WORLD_SURFACE",
            Self::OceanFloorWg => "OCEAN_FLOOR_WG",
            Self::OceanFloor => "OCEAN_FLOOR",
            Self::MotionBlocking => "MOTION_BLOCKING",
            Self::MotionBlockingNoLeaves => "MOTION_BLOCKING_NO_LEAVES",
        }
    }
}

/// The heightmaps of a chunk. A value is the height of the first free block above the bottom of the
/// dimension, as vanilla stores it. A column with no block has 0.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Heightmaps {
    maps: [Option<Arc<[u16; 256]>>; 6],
}

impl Heightmaps {
    /// The value of a column (`x` and `z` 0 to 15), if this kind is set.
    #[must_use]
    pub fn get(&self, kind: HeightmapKind, x: usize, z: usize) -> Option<u16> {
        let map = self.maps[kind as usize].as_ref()?;
        map.get((z & 15) * 16 + (x & 15)).copied()
    }

    /// Sets the whole map of a kind. A map that stays the same stays shared with the clones.
    pub fn set_map(&mut self, kind: HeightmapKind, values: [u16; 256]) {
        if self.map(kind) != Some(&values) {
            self.maps[kind as usize] = Some(Arc::new(values));
        }
    }

    /// Sets the value of one column (`x` and `z` 0 to 15) of a map that is set. The map is
    /// written in place, and copied first only where a clone shares it.
    pub fn set(&mut self, kind: HeightmapKind, x: usize, z: usize, value: u16) {
        let at = (z & 15) * 16 + (x & 15);
        let Some(map) = &mut self.maps[kind as usize] else {
            return;
        };
        if map.get(at).is_some_and(|old| *old != value)
            && let Some(old) = Arc::make_mut(map).get_mut(at)
        {
            *old = value;
        }
    }

    /// The whole map of a kind, in `z * 16 + x` order, if it is set.
    #[must_use]
    pub fn map(&self, kind: HeightmapKind) -> Option<&[u16; 256]> {
        self.maps[kind as usize].as_deref()
    }

    /// The map packed as vanilla writes it: `ceil_log2(height + 1)` bits for each column.
    #[must_use]
    pub fn pack(&self, kind: HeightmapKind, dimension_height: i32) -> Option<Vec<u64>> {
        let map = self.map(kind)?;
        let bits = ceil_log2(u32::try_from(dimension_height).unwrap_or(0) + 1).max(1);
        Some(pack(bits, &map.map(u32::from)))
    }

    /// Reads a packed map back and sets it.
    ///
    /// # Errors
    ///
    /// Fails if the word count does not fit the dimension height.
    pub fn unpack(
        &mut self,
        kind: HeightmapKind,
        dimension_height: i32,
        words: Vec<u64>,
    ) -> Result<(), WorldError> {
        let bits = ceil_log2(u32::try_from(dimension_height).unwrap_or(0) + 1).max(1);
        let storage = BitStorage::from_words(bits, 256, words)?;
        let mut values = [0u16; 256];
        for (i, v) in values.iter_mut().enumerate() {
            *v = u16::try_from(storage.get(i)).unwrap_or(u16::MAX);
        }
        self.set_map(kind, values);
        Ok(())
    }
}
