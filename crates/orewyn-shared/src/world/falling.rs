//! A falling block or primed TNT as chunk data holds it.

use crate::world::prelude::*;

/// A block that was in the air when its chunk was saved.
#[derive(Debug, Clone)]
pub struct SavedFall {
    /// The block state that falls.
    pub state: u32,
    /// The middle of its lower face.
    pub position: [f64; 3],
    /// Blocks per tick.
    pub motion: [f64; 3],
    /// Ticks fallen.
    pub time: u32,
    /// Ticks until primed TNT explodes. `None` is for a falling block.
    pub fuse: Option<u16>,
    /// Every other field of the entity as network NBT, written back as it was. It is empty for an
    /// entity that the running world made.
    pub nbt: Vec<u8>,
}

/// By the bits of the numbers, so that a chunk stays `Eq`.
impl PartialEq for SavedFall {
    fn eq(&self, other: &Self) -> bool {
        let bits = |v: [f64; 3]| v.map(f64::to_bits);
        (self.state, self.time, self.fuse, &self.nbt)
            == (other.state, other.time, other.fuse, &other.nbt)
            && bits(self.position) == bits(other.position)
            && bits(self.motion) == bits(other.motion)
    }
}

impl Eq for SavedFall {}
