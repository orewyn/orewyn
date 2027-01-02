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

mod memory;

/// The first value that does not fit in 9 bits.
const TALL: u16 = 1 << 9;

/// The values of one map. Each map has one form only, so that equal values compare equal.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Map {
    /// Every value is below [`TALL`], as in a dimension of the vanilla game.
    Low(Arc<Low>),
    /// A value is [`TALL`] or more, as in a tall dimension of a data pack.
    Tall(Arc<[u16; 256]>),
}

/// 256 values of 9 bits in 288 bytes: the low 8 bits of each, and one word of ninth bits for
/// every 64. A read needs no division.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Low {
    low: [u8; 256],
    ninth: [u64; 4],
}

impl Low {
    fn get(&self, at: usize) -> u16 {
        let bit = self.ninth.get(at / 64).map_or(0, |w| (w >> (at % 64)) & 1);
        let low = self.low.get(at).copied().unwrap_or(0);
        u16::from(low) | u16::from(bit != 0) << 8
    }

    /// Stores a value below [`TALL`].
    fn set(&mut self, at: usize, value: u16) {
        if let (Some(low), Some(word)) = (self.low.get_mut(at), self.ninth.get_mut(at / 64)) {
            let [bits, ninth] = value.to_le_bytes();
            *low = bits;
            *word = *word & !(1 << (at % 64)) | u64::from(ninth & 1) << (at % 64);
        }
    }
}

impl Map {
    fn new(values: &[u16; 256]) -> Self {
        if values.iter().any(|v| *v >= TALL) {
            return Self::Tall(Arc::new(*values));
        }
        let mut low = Low {
            low: [0; 256],
            ninth: [0; 4],
        };
        for (at, &value) in values.iter().enumerate() {
            low.set(at, value);
        }
        Self::Low(Arc::new(low))
    }

    fn get(&self, at: usize) -> u16 {
        match self {
            Self::Low(map) => map.get(at),
            Self::Tall(map) => map.get(at).copied().unwrap_or(0),
        }
    }

    fn values(&self) -> [u16; 256] {
        match self {
            Self::Low(map) => core::array::from_fn(|at| map.get(at)),
            Self::Tall(map) => **map,
        }
    }

    fn set(&mut self, at: usize, value: u16) {
        match self {
            Self::Low(map) if value < TALL => Arc::make_mut(map).set(at, value),
            _ => {
                let mut values = self.values();
                if let Some(old) = values.get_mut(at) {
                    *old = value;
                }
                *self = Self::new(&values);
            }
        }
    }
}

/// The heightmaps of a chunk. A value is the height of the first free block above the bottom of the
/// dimension, as vanilla stores it. A column with no block has 0.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Heightmaps {
    maps: [Option<Map>; 6],
}

impl Heightmaps {
    /// The value of a column (`x` and `z` 0 to 15), if this kind is set.
    #[must_use]
    pub fn get(&self, kind: HeightmapKind, x: usize, z: usize) -> Option<u16> {
        let map = self.maps[kind as usize].as_ref()?;
        Some(map.get((z & 15) * 16 + (x & 15)))
    }

    /// Sets the whole map of a kind. A map that stays the same stays shared with the clones.
    pub fn set_map(&mut self, kind: HeightmapKind, values: [u16; 256]) {
        if self.map(kind) != Some(values) {
            self.maps[kind as usize] = Some(Map::new(&values));
        }
    }

    /// Sets the value of one column (`x` and `z` 0 to 15) of a map that is set. The map is
    /// written in place, and copied first only where a clone shares it.
    pub fn set(&mut self, kind: HeightmapKind, x: usize, z: usize, value: u16) {
        let at = (z & 15) * 16 + (x & 15);
        if let Some(map) = &mut self.maps[kind as usize]
            && map.get(at) != value
        {
            map.set(at, value);
        }
    }

    /// The whole map of a kind, in `z * 16 + x` order, if it is set. It is unpacked here, so
    /// read one column with [`Self::get`].
    #[must_use]
    pub fn map(&self, kind: HeightmapKind) -> Option<[u16; 256]> {
        self.maps[kind as usize].as_ref().map(Map::values)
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

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    const KIND: HeightmapKind = HeightmapKind::WorldSurface;

    proptest! {
        /// A map reads as it was written, through both forms, and equals one made at once.
        #[test]
        fn values_come_back(
            start in proptest::collection::vec(0u16..600, 256),
            writes in proptest::collection::vec((0usize..256, 0u16..600), 0..40),
        ) {
            let mut values: [u16; 256] = core::array::from_fn(|at| start[at]);
            let mut maps = Heightmaps::default();
            maps.set_map(KIND, values);
            let before = maps.clone();
            for (at, value) in writes {
                values[at] = value;
                maps.set(KIND, at % 16, at / 16, value);
                prop_assert_eq!(maps.get(KIND, at % 16, at / 16), Some(value));
            }
            let mut whole = Heightmaps::default();
            whole.set_map(KIND, values);
            prop_assert_eq!(maps.map(KIND), Some(values));
            prop_assert_eq!(&maps, &whole);
            prop_assert_eq!(before.map(KIND), Some(core::array::from_fn(|at| start[at])));
        }

        /// Values on both sides of 9 bits, where the form changes.
        #[test]
        fn a_tall_column_comes_and_goes(at in 0usize..256, value in 500u16..=u16::MAX) {
            let mut maps = Heightmaps::default();
            maps.set_map(KIND, [511; 256]);
            let low = maps.clone();
            maps.set(KIND, at % 16, at / 16, value);
            prop_assert_eq!(maps.get(KIND, at % 16, at / 16), Some(value));
            maps.set(KIND, at % 16, at / 16, 511);
            prop_assert_eq!(maps, low);
        }
    }
}
