//! The blocks of everything built on the island, grouped by chunk. Later blocks replace
//! earlier ones, so a build can paint over itself.

use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use loam::kit::geom::BlockPos;

/// Block states by position; the key starts with the chunk so that a chunk is a range.
#[derive(Default)]
pub struct Model(BTreeMap<(i32, i32, i32, i32, i32), &'static str>);

impl Model {
    /// Puts one block.
    pub fn put(&mut self, p: BlockPos, state: &'static str) {
        self.0.insert((p.x >> 4, p.z >> 4, p.x, p.y, p.z), state);
    }

    /// Puts the positions of a `loam::kit` shape, and passes on its error.
    pub fn shape<E: core::fmt::Display>(
        &mut self,
        positions: Result<Vec<BlockPos>, E>,
        state: &'static str,
    ) -> Result<(), String> {
        for p in positions.map_err(|e| e.to_string())? {
            self.put(p, state);
        }
        Ok(())
    }

    /// The blocks of one chunk, as `(x, y, z, state)`.
    pub fn chunk(&self, cx: i32, cz: i32) -> impl Iterator<Item = (i32, i32, i32, &'static str)> {
        let lowest = (cx, cz, i32::MIN, i32::MIN, i32::MIN);
        let highest = (cx, cz, i32::MAX, i32::MAX, i32::MAX);
        self.0
            .range(lowest..=highest)
            .map(|((.., x, y, z), s)| (*x, *y, *z, *s))
    }
}
