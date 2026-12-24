//! An armour stand, item frame or painting as chunk data holds it
//! ([ADR i0190](../../../../docs/adr/i0190-placed-entities-live-in-their-chunk.md)).

use crate::world::prelude::{Box, String, Vec};

/// An entity that players place and that never moves by itself.
#[derive(Debug, Clone)]
pub struct SavedPlaced {
    /// Its UUID.
    pub uuid: [u8; 16],
    /// Where it is saved: the feet of a stand, the middle of a hanging entity.
    pub position: [f64; 3],
    /// `[yaw, pitch]`.
    pub rotation: [f32; 2],
    /// What it is.
    pub body: PlacedBody,
    /// The whole entity as network NBT, written back as it was; empty for one that the
    /// running world made.
    pub nbt: Vec<u8>,
}

/// What kind of entity, with what clients see of it.
#[derive(Debug, Clone)]
pub enum PlacedBody {
    /// An armour stand.
    Stand(Box<Stand>),
    /// An item frame.
    Frame(Frame),
    /// A painting.
    Painting {
        /// The block it occupies, the lower middle one of a large painting.
        block: [i32; 3],
        /// The side it faces, 0 (down) to 5 (east).
        facing: u8,
        /// The variant, such as `minecraft:kebab`.
        variant: String,
    },
}

/// What clients see of an armour stand.
#[derive(Debug, Clone, Default)]
pub struct Stand {
    /// Small ([`Stand::SMALL`]), arms, no base plate and marker, as the bits of its flags.
    pub flags: u8,
    /// Whether it is invisible.
    pub invisible: bool,
    /// The rotations of head, body, left and right arm, left and right leg; `None` for the
    /// default.
    pub pose: [Option<[f32; 3]>; 6],
    /// What it holds and wears, as the network NBT of each stack: main hand, off hand, feet,
    /// legs, chest, head.
    pub equipment: [Vec<u8>; 6],
}

impl Stand {
    /// The bit of a small stand.
    pub const SMALL: u8 = 0x01;
    /// The bit of a stand with arms.
    pub const ARMS: u8 = 0x04;
    /// The bit of a stand without a base plate.
    pub const NO_BASE_PLATE: u8 = 0x08;
    /// The bit of a marker, which has no hit box.
    pub const MARKER: u8 = 0x10;
}

/// What clients see of an item frame.
#[derive(Debug, Clone, Default)]
pub struct Frame {
    /// Whether it glows.
    pub glowing: bool,
    /// The block it occupies.
    pub block: [i32; 3],
    /// The side it faces, 0 (down) to 5 (east).
    pub facing: u8,
    /// The stack in it as network NBT; empty for none.
    pub item: Vec<u8>,
    /// The rotation of the item, 0 to 7.
    pub turn: u8,
    /// Whether it is invisible.
    pub invisible: bool,
}

impl SavedPlaced {
    /// The block that a hanging entity occupies; `None` for a stand.
    #[must_use]
    pub const fn hangs(&self) -> Option<([i32; 3], u8)> {
        match &self.body {
            PlacedBody::Stand(_) => None,
            PlacedBody::Frame(f) => Some((f.block, f.facing)),
            PlacedBody::Painting { block, facing, .. } => Some((*block, *facing)),
        }
    }
}

/// By the UUID and the saved bytes, so that a chunk stays `Eq`: what the running world makes
/// never changes.
impl PartialEq for SavedPlaced {
    fn eq(&self, other: &Self) -> bool {
        (self.uuid, &self.nbt) == (other.uuid, &other.nbt)
    }
}

impl Eq for SavedPlaced {}
