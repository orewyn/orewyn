//! A minecart as chunk data holds it.

use crate::world::prelude::*;

/// A minecart that was in a chunk when the chunk was saved.
#[derive(Debug, Clone, Default)]
pub struct SavedCart {
    /// The middle of its lower face.
    pub position: [f64; 3],
    /// Blocks per tick.
    pub motion: [f64; 3],
    /// Yaw and pitch in degrees.
    pub rotation: [f32; 2],
    /// Whether it rides backwards, which turns its yaw around.
    pub flipped: bool,
    /// Every other field of the entity as network NBT, written back as it was; empty for a
    /// cart that the running world made.
    pub nbt: Vec<u8>,
}

/// By the bits of the numbers, so that a chunk stays `Eq`.
impl PartialEq for SavedCart {
    fn eq(&self, other: &Self) -> bool {
        let bits = |v: [f64; 3]| v.map(f64::to_bits);
        (self.flipped, &self.nbt) == (other.flipped, &other.nbt)
            && self.rotation.map(f32::to_bits) == other.rotation.map(f32::to_bits)
            && bits(self.position) == bits(other.position)
            && bits(self.motion) == bits(other.motion)
    }
}

impl Eq for SavedCart {}
