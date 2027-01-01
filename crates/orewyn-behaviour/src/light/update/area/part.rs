//! What an update finds out about one chunk, and the bytes of its light sections.

use std::cell::OnceCell;

use orewyn_shared::world::{LIGHT_BYTES, SectionLight};

/// The bytes of a light section: one nibble for each cell.
pub(super) type Nibbles = [u8; LIGHT_BYTES];

/// The bytes of a section of each level, so that every section is read the same way.
pub(super) static UNIFORM: [Nibbles; 16] = {
    let mut sections = [[0; LIGHT_BYTES]; 16];
    let mut level: u8 = 0;
    while level < 16 {
        sections[level as usize] = [level * 0x11; LIGHT_BYTES];
        level += 1;
    }
    sections
};

/// The bytes that read as `stored` does.
pub(super) fn bytes(stored: &SectionLight) -> &Nibbles {
    match stored {
        SectionLight::Data(data) => data,
        SectionLight::Uniform(level) => &UNIFORM[usize::from(*level & 15)],
        SectionLight::Unlit => &UNIFORM[0],
    }
}

/// What the update has found out about one chunk.
pub(super) struct Part<'a> {
    /// The chunks to the north, south, west and east.
    pub(super) beside: [usize; 4],
    /// The block light sections, then the sky light sections.
    pub(super) sections: Box<[Section<'a>]>,
}

/// One light section of the area. Most are never looked at, so nothing is found before it is.
#[derive(Default)]
pub(super) struct Section<'a> {
    /// The bytes of the section as the chunk has it; `None` if it has none, which is a wall.
    pub(super) stored: OnceCell<Option<&'a Nibbles>>,
    /// The bytes with what was written.
    pub(super) written: Option<Box<Nibbles>>,
}

/// The level of data that has the same level in every cell.
pub(super) fn only_level(data: &[u8; LIGHT_BYTES]) -> Option<u8> {
    let first = data.first().copied().unwrap_or(0);
    let same = first >> 4 == first & 15 && data.iter().all(|b| *b == first);
    same.then_some(first & 15)
}
