//! An armour stand, item frame, painting, end crystal or cushion as chunk data holds it
//! ([ADR-0262](../../../../docs/adr/ADR-0262-placed-entities-live-in-their-chunk.md)).

mod row;

pub use row::PlacedEntity;

use crate::world::prelude::{Box, String, Vec};

/// Vanilla's distance from the middle of a block to the middle of what hangs in it.
const DEPTH: f64 = 0.468_75;

/// The step out of each face, 0 (down) to 5 (east).
const NORMALS: [[i32; 3]; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
    [-1, 0, 0],
    [1, 0, 0],
];

/// The step out of `face`. There is none for a number that is no face.
#[must_use]
pub fn normal(face: u8) -> [i32; 3] {
    *NORMALS.get(usize::from(face)).unwrap_or(&[0; 3])
}

/// The face counterclockwise of a side, which a painting grows towards. Up and down have
/// none, and only item frames of one block face them.
#[must_use]
pub const fn widening(face: u8) -> u8 {
    match face {
        2 => 4,
        3 => 5,
        4 => 3,
        _ => 2,
    }
}

/// The middle of a hanging entity of this size in `block`, which is where it is saved.
#[must_use]
pub fn hanging_middle(block: [i32; 3], face: u8, [width, height]: [u8; 2]) -> [f64; 3] {
    let even = |size: u8| if size.is_multiple_of(2) { 0.5 } else { 0.0 };
    let out = normal(face).map(f64::from);
    let side = normal(widening(face)).map(f64::from);
    let mut at = block.map(|v| f64::from(v) + 0.5);
    for ((a, n), s) in at.iter_mut().zip(out).zip(side) {
        *a += s * even(width) - n * DEPTH;
    }
    at[1] += even(height);
    at
}

/// `[yaw, pitch]` of an entity that faces this way.
#[must_use]
pub const fn hanging_rotation(face: u8) -> [f32; 2] {
    match face {
        0 => [0.0, 90.0],
        1 => [0.0, -90.0],
        2 => [180.0, 0.0],
        4 => [90.0, 0.0],
        5 => [270.0, 0.0],
        _ => [0.0, 0.0],
    }
}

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
    /// The whole entity as network NBT, written back as it was. It is empty for one that the
    /// running world made.
    pub nbt: Vec<u8>,
    /// What plugins store on it, as `host:data` answers it.
    pub values: Vec<u8>,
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
    /// An end crystal.
    Crystal {
        /// Whether it stands on a plate of bedrock, as the ones of the End do.
        show_bottom: bool,
        /// The block that its beam points at. `None` is for no beam.
        beam: Option<[i32; 3]>,
    },
    /// A cushion.
    Cushion {
        /// The number of its dye colour, from 0 (white) to 15 (black).
        color: u8,
    },
}

/// What clients see of an armour stand.
#[derive(Debug, Clone, Default)]
pub struct Stand {
    /// Small ([`Stand::SMALL`]), arms, no base plate and marker, as the bits of its flags.
    pub flags: u8,
    /// Whether it is invisible.
    pub invisible: bool,
    /// The rotations of head, body, left and right arm, left and right leg. `None` is for the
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
    /// The stack in it as network NBT. It is empty for none.
    pub item: Vec<u8>,
    /// The rotation of the item, 0 to 7.
    pub turn: u8,
    /// Whether it is invisible.
    pub invisible: bool,
}

impl SavedPlaced {
    /// The block that a hanging entity occupies. `None` is for one that does not hang.
    #[must_use]
    pub const fn hangs(&self) -> Option<([i32; 3], u8)> {
        match &self.body {
            PlacedBody::Stand(_) | PlacedBody::Crystal { .. } | PlacedBody::Cushion { .. } => None,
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
