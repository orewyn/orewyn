//! One decoration at a time over chunks that the caller loads, for a served world: the caller
//! keeps what each decoration changed and chooses what every chunk holds before the next one.

use super::FeatureWorld;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::features::promote::promote;
use crate::vanilla::worldgen::features::region::{ChunkChanges, ChunkData};

/// The 3 by 3 chunks around a chunk, as offsets from it.
fn offsets() -> impl Iterator<Item = (i32, i32)> {
    (-1..=1).flat_map(|dz| (-1..=1).map(move |dx| (dx, dz)))
}

/// What decorating one chunk changed in the 3 by 3 chunks around it.
pub struct Decoration {
    /// In the order of [`offsets`].
    chunks: Vec<ChunkChanges>,
}

impl Decoration {
    /// What an old chunk's decoration changes: nothing, since it is never decorated again.
    #[must_use]
    pub fn none() -> Self {
        Self { chunks: Vec::new() }
    }

    /// The changes to the chunk at `offset` from the decorated chunk, if it is one of the 9.
    #[must_use]
    pub fn of(&self, offset: (i32, i32)) -> Option<&ChunkChanges> {
        let at = offsets().position(|o| o == offset)?;
        self.chunks.get(at)
    }
}

impl FeatureWorld {
    /// Forgets every chunk.
    pub fn clear(&mut self) {
        self.retain(|_| false);
    }

    /// Adds the chunk at `pos`: its terrain, then what `earlier` decorations changed in it, in
    /// the order in which they ran.
    pub fn load<'a>(
        &mut self,
        pos: (i32, i32),
        terrain: ChunkData,
        earlier: impl IntoIterator<Item = &'a ChunkChanges>,
    ) {
        self.insert_chunk(pos, terrain);
        if let Some(chunk) = self.region.chunk_mut(pos) {
            for changes in earlier {
                chunk.apply(changes);
            }
        }
    }

    fn loaded(&self, pos: (i32, i32)) -> Result<&ChunkData, DataError> {
        let chunk = self.region.chunk(pos);
        chunk.ok_or_else(|| DataError::invalid("decoration of a chunk that is not loaded"))
    }

    /// Updates the blocks that decoration marked in the chunk at `pos`, as vanilla does when the
    /// chunk becomes full. A marked block at a border reads the chunk beside it, so load that.
    pub fn promote(&mut self, pos: (i32, i32)) {
        promote(&mut self.region, pos);
    }

    /// Decorates chunk `(cx, cz)`, whose 3 by 3 chunks are loaded, and returns what changed.
    ///
    /// # Errors
    /// When the data of a feature is missing or malformed, or a chunk is not loaded.
    pub fn record(&mut self, cx: i32, cz: i32) -> Result<Decoration, DataError> {
        let around: Vec<(i32, i32)> = offsets().map(|(dx, dz)| (cx + dx, cz + dz)).collect();
        let before = around
            .iter()
            .map(|pos| self.loaded(*pos).cloned())
            .collect::<Result<Vec<_>, _>>()?;
        self.decorate_chunk(cx, cz)?;
        let chunks = around
            .iter()
            .zip(&before)
            .map(|(pos, then)| Ok(self.loaded(*pos)?.changes_since(then)))
            .collect::<Result<_, DataError>>()?;
        Ok(Decoration { chunks })
    }
}
