//! The picture that a client builds from the updates of one map.

use crate::protocol::generated::play::clientbound::MapItemData;
use crate::protocol::generated::types::{MapColorPatch, MapDecoration};

/// The pixels along each side of a map.
const SIDE: usize = 128;

/// A map as a client has it.
#[derive(Debug, Clone)]
pub struct MapPicture {
    /// The map.
    pub id: i32,
    /// Its scale.
    pub scale: i8,
    /// Whether it is locked.
    pub locked: bool,
    /// The colour of each pixel, row by row from north to south.
    pub colors: Vec<u8>,
    /// The markers, as last sent.
    pub markers: Vec<MapDecoration>,
}

impl Default for MapPicture {
    fn default() -> Self {
        Self {
            id: -1,
            scale: 0,
            locked: false,
            colors: vec![0; SIDE * SIDE],
            markers: Vec::new(),
        }
    }
}

impl MapPicture {
    /// Takes in one update.
    pub fn apply(&mut self, update: &MapItemData) {
        self.id = update.map_id.0;
        self.scale = update.scale;
        self.locked = update.locked;
        if let Some(markers) = &update.decorations {
            self.markers = markers.to_vec();
        }
        let MapColorPatch::Patch {
            width,
            height,
            start_x,
            start_y,
            colors,
        } = &update.colors
        else {
            return;
        };
        let rows = colors.chunks(usize::from(*width).max(1));
        for (z, row) in rows.take(usize::from(*height)).enumerate() {
            let at = (usize::from(*start_y) + z) * SIDE + usize::from(*start_x);
            if let Some(pixels) = self.colors.get_mut(at..at + row.len()) {
                pixels.copy_from_slice(row);
            }
        }
    }

    /// One line of hexadecimal for each row of pixels.
    #[must_use]
    pub fn to_text(&self) -> String {
        let row = |row: &[u8]| row.iter().map(|c| format!("{c:02x}")).collect::<String>();
        self.colors.chunks(SIDE).map(|r| row(r) + "\n").collect()
    }
}
