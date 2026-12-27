//! A filled map: what the save keeps of it, what a client is sent and what it draws from.

use std::collections::BTreeMap;

/// The pixels along each side of a map.
pub const SIDE: usize = 128;
/// The furthest scale of a map: one pixel for 16 by 16 blocks.
pub const MAX_SCALE: u8 = 4;

/// The data of one map, which every item with its ID shows.
#[derive(Debug, Clone, PartialEq)]
pub struct MapData {
    /// The world that the map shows.
    pub dimension: String,
    /// `[x, z]` of the block in the middle.
    pub center: [i32; 2],
    /// Each pixel covers `1 << scale` blocks a side.
    pub scale: u8,
    /// Whether markers show players and frames.
    pub tracking: bool,
    /// Whether markers stay at the edge however far off what they mark is.
    pub unlimited: bool,
    /// The drawing never changes again.
    pub locked: bool,
    /// The colour of each pixel, row by row from north to south.
    pub colors: Vec<u8>,
    /// The frames that hold this map.
    pub frames: Vec<MapFrame>,
    /// The banners marked on the map.
    pub banners: Vec<MapBanner>,
}

/// A frame that holds a map, as the save names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MapFrame {
    /// The block that the frame is in.
    pub pos: [i32; 3],
    /// The direction it faces, in degrees from south.
    pub rotation: i32,
    /// The entity ID that the frame had.
    pub entity: i32,
}

impl MapData {
    /// An empty map of the grid cell of `scale` that holds the block `(x, z)`, as vanilla's
    /// `createFresh`.
    #[must_use]
    pub fn fresh(dimension: &str, [x, z]: [i32; 2], scale: u8) -> Self {
        let scale = scale.min(MAX_SCALE);
        let size = 128_i32 << scale;
        let center = |at: i32| {
            let cell = at.saturating_add(64).div_euclid(size);
            cell.saturating_mul(size).saturating_add(size / 2 - 64)
        };
        Self {
            dimension: dimension.to_owned(),
            center: [center(x), center(z)],
            scale,
            tracking: true,
            unlimited: false,
            locked: false,
            colors: vec![0; SIDE * SIDE],
            frames: Vec::new(),
            banners: Vec::new(),
        }
    }

    /// Vanilla's `scaled`: an empty map one step further out.
    #[must_use]
    pub fn scaled(&self) -> Self {
        let next = self.scale.saturating_add(1);
        Self {
            tracking: self.tracking,
            unlimited: self.unlimited,
            ..Self::fresh(&self.dimension, self.center, next)
        }
    }

    /// Vanilla's `locked`: everything but the item frames, and no more changes.
    #[must_use]
    pub fn locked(&self) -> Self {
        Self {
            locked: true,
            frames: Vec::new(),
            ..self.clone()
        }
    }
}

/// A banner that a map marks.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MapBanner {
    /// The block of the banner.
    pub pos: [i32; 3],
    /// The dye colour, such as `red`.
    pub color: String,
    /// The text component of its name, as network NBT.
    pub name: Option<Vec<u8>>,
}

/// A marker as a client draws it.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Marker {
    /// The ID in the map decoration type registry.
    pub kind: i32,
    /// From -128 (west) to 127.
    pub x: i8,
    /// From -128 (north) to 127.
    pub z: i8,
    /// Sixteenths of a turn.
    pub rotation: i8,
    /// The text component under the marker, as network NBT.
    pub name: Option<Vec<u8>>,
}

/// The rectangle of a map that changed.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MapPatch {
    /// The west edge.
    pub x: u8,
    /// The north edge.
    pub z: u8,
    /// Pixels from west to east.
    pub width: u8,
    /// Pixels from north to south.
    pub height: u8,
    /// Row by row.
    pub colors: Vec<u8>,
}

/// What one client is sent of a map.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct MapUpdate {
    /// The map.
    pub id: i32,
    /// Its scale.
    pub scale: u8,
    /// Whether it is locked.
    pub locked: bool,
    /// Every marker, if any changed.
    pub markers: Option<Vec<Marker>>,
    /// The pixels that changed, if any did.
    pub patch: Option<MapPatch>,
}

/// The vanilla data that maps are shown with.
#[derive(Debug, Clone, Default)]
pub struct MapRules {
    /// The ID of each map decoration type.
    pub markers: BTreeMap<String, i32>,
}
