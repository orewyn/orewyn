//! The chunk that the generator writes into: blocks by state name, and the height of each
//! column.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};

use orewyn::chunks::Chunk;
use orewyn::world::host::blocks::read;

/// One chunk under construction.
pub struct Canvas<'a> {
    chunk: &'a mut Chunk,
    /// The block state ID of each name that has been asked for, kept across chunks.
    ids: &'a mut BTreeMap<String, u32>,
    /// The height of each column: blocks above the bottom of the world, plus one.
    pub heights: [u16; 256],
    /// The first name that the registry does not know.
    error: Option<String>,
}

impl<'a> Canvas<'a> {
    pub fn new(chunk: &'a mut Chunk, ids: &'a mut BTreeMap<String, u32>) -> Self {
        Self {
            chunk,
            ids,
            heights: [0; 256],
            error: None,
        }
    }

    /// The position of the chunk's first column.
    pub fn origin(&self) -> (i32, i32) {
        (self.chunk.pos.x * 16, self.chunk.pos.z * 16)
    }

    fn id(&mut self, name: &str) -> Option<u32> {
        if let Some(id) = self.ids.get(name) {
            return Some(*id);
        }
        match read::state_id(name) {
            Ok(id) => {
                self.ids.insert(name.to_string(), id);
                Some(id)
            }
            Err(e) => {
                self.error.get_or_insert(e);
                None
            }
        }
    }

    /// Puts one block; positions outside the chunk are ignored.
    pub fn set(&mut self, x: i32, y: i32, z: i32, name: &str) {
        if x >> 4 != self.chunk.pos.x || z >> 4 != self.chunk.pos.z {
            return;
        }
        let Some(id) = self.id(name) else { return };
        self.chunk.set_block(x, y, z, id);
        let column = usize::try_from((z & 15) * 16 + (x & 15)).unwrap_or(0);
        let height = u16::try_from(y - self.chunk.dimension.min_y + 1).unwrap_or(0);
        if let Some(h) = self.heights.get_mut(column) {
            *h = (*h).max(height);
        }
    }

    /// The column heights, or the error of an unknown block name.
    pub fn finish(self) -> Result<[u16; 256], String> {
        match self.error {
            Some(e) => Err(e),
            None => Ok(self.heights),
        }
    }
}
