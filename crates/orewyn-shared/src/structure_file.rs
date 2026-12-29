//! Read a vanilla structure file (`.nbt`), as a structure block saves it: the size, the
//! blocks it lists and their block entities. A position that the file leaves out (a
//! `structure_void`) is not listed, so placing the structure keeps what is there.
//! Entities are not read.
//!
//! ```no_run
//! use orewyn_shared::structure_file::Structure;
//!
//! # let bytes: &[u8] = &[];
//! let house = Structure::read(bytes)?;
//! for block in &house.blocks {
//!     let state = &house.palette[block.state];
//!     let _ = (block.pos, state, &block.entity);
//! }
//! # Ok::<(), orewyn_shared::structure_file::Error>(())
//! ```

use crate::world::BlockPos;
use alloc::string::String;
use alloc::vec::Vec;

use crate::nbt::{self, Tag, gzip};
use crate::schematic::{MAX_BYTES, MAX_VOLUME};

/// Why a structure file could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The gzip wrapper, the deflate data or the NBT is bad.
    Format(&'static str),
    /// A required field is missing or has the wrong type.
    Missing(&'static str),
    /// The structure lists more than [`MAX_VOLUME`] blocks.
    TooLarge,
    /// A block does not fit the size or the palette.
    BadData(&'static str),
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Format(why) | Self::BadData(why) => {
                write!(f, "the structure is not valid: {why}")
            }
            Self::Missing(field) => write!(f, "the structure has no valid `{field}`"),
            Self::TooLarge => write!(f, "the structure lists more than {MAX_VOLUME} blocks"),
        }
    }
}

impl core::error::Error for Error {}

impl From<nbt::Error> for Error {
    fn from(e: nbt::Error) -> Self {
        match e {
            nbt::Error::Gzip(why) | nbt::Error::Nbt(why) => Self::Format(why),
        }
    }
}

impl From<crate::schematic::Error> for Error {
    fn from(e: crate::schematic::Error) -> Self {
        use crate::schematic::Error as From;
        match e {
            From::Gzip(why) | From::Nbt(why) | From::BadData(why) => Self::Format(why),
            From::Missing(field) => Self::Missing(field),
            From::TooLarge => Self::TooLarge,
        }
    }
}

/// One block that a structure places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Block {
    /// Where it is, from the structure's lowest corner.
    pub pos: BlockPos,
    /// Its state, as an index into [`Structure::palette`].
    pub state: usize,
    /// The data of its block entity, with its type as `id`, as network NBT: a compound tag
    /// with no name.
    pub entity: Option<Vec<u8>>,
}

// ponytail: entities are skipped, and of the palettes of a structure with several (such as a
// shipwreck) only the first is read. Upgrade path: keep them when a plugin asks for them.
/// A structure's size, palette and blocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Structure {
    /// The size along x, y and z.
    pub size: BlockPos,
    /// The Minecraft data version it was saved with.
    pub data_version: i32,
    /// Block states, such as `minecraft:oak_stairs[facing=east,half=bottom]`.
    pub palette: Vec<String>,
    /// The blocks, in the order of the file.
    pub blocks: Vec<Block>,
}

impl Structure {
    /// Reads a gzip-compressed structure file.
    ///
    /// # Errors
    /// [`Error`] names what is wrong. Nothing is read in part.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        Self::from_nbt(&gzip::inflate(bytes, MAX_BYTES)?)
    }

    /// Reads an uncompressed structure file.
    ///
    /// # Errors
    /// [`Error`] names what is wrong.
    pub fn from_nbt(bytes: &[u8]) -> Result<Self, Error> {
        let root = nbt::read(bytes)?;
        let size = triple(root.get("size")).ok_or(Error::Missing("size"))?;
        let palette = match (root.get("palette"), root.get("palettes")) {
            (Some(Tag::List(states)), _) => states,
            (None, Some(Tag::List(palettes))) => match palettes.first() {
                Some(Tag::List(states)) => states,
                _ => return Err(Error::Missing("palettes")),
            },
            _ => return Err(Error::Missing("palette")),
        };
        let palette: Vec<String> = palette.iter().map(state).collect::<Result<_, _>>()?;
        let Some(Tag::List(blocks)) = root.get("blocks") else {
            return Err(Error::Missing("blocks"));
        };
        if u64::try_from(blocks.len()).map_or(true, |n| n > MAX_VOLUME) {
            return Err(Error::TooLarge);
        }
        let blocks = blocks
            .iter()
            .map(|b| block(b, size, palette.len()))
            .collect::<Result<_, _>>()?;
        let data_version = root.get("DataVersion").and_then(Tag::int).unwrap_or(0);
        Ok(Self {
            size: size.into(),
            data_version: i32::try_from(data_version).unwrap_or(0),
            palette,
            blocks,
        })
    }
}

/// A list of three ints.
fn triple(tag: Option<&Tag>) -> Option<[i32; 3]> {
    let Some(Tag::List(items)) = tag else {
        return None;
    };
    let ints = items.iter().map(|t| i32::try_from(t.int()?).ok());
    <[i32; 3]>::try_from(ints.collect::<Option<Vec<_>>>()?).ok()
}

/// A palette entry as `name[property=value,...]`. Vanilla 26 writes `id` and `properties`,
/// and older versions `Name` and `Properties`.
fn state(entry: &Tag) -> Result<String, Error> {
    let either = |new, old| entry.get(new).or_else(|| entry.get(old));
    let Some(Tag::String(name)) = either("id", "Name") else {
        return Err(Error::Missing("id"));
    };
    let mut out = name.clone();
    if let Some(Tag::Compound(properties)) = either("properties", "Properties") {
        for (i, (property, value)) in properties.iter().enumerate() {
            let Tag::String(value) = value else {
                return Err(Error::Missing("properties"));
            };
            out.push(if i == 0 { '[' } else { ',' });
            out.push_str(property);
            out.push('=');
            out.push_str(value);
        }
        if !properties.is_empty() {
            out.push(']');
        }
    }
    Ok(out)
}

fn block(tag: &Tag, size: [i32; 3], palette: usize) -> Result<Block, Error> {
    let pos = triple(tag.get("pos")).ok_or(Error::Missing("pos"))?;
    if (0..3).any(|i| pos[i] < 0 || pos[i] >= size[i]) {
        return Err(Error::BadData("a block outside the size"));
    }
    let state = tag.get("state").and_then(Tag::int);
    let state = state
        .and_then(|s| usize::try_from(s).ok())
        .filter(|s| *s < palette)
        .ok_or(Error::BadData("a block state outside the palette"))?;
    let entity = match tag.get("nbt") {
        Some(data @ Tag::Compound(_)) => {
            let mut out = alloc::vec![10];
            nbt::write_payload(data, &mut out);
            Some(out)
        }
        Some(_) => return Err(Error::Missing("nbt")),
        None => None,
    };
    Ok(Block {
        pos: pos.into(),
        state,
        entity,
    })
}

#[cfg(test)]
mod tests;
