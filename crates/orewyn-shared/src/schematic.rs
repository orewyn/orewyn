//! Read a Sponge schematic (`.schem`, versions 2 and 3) and write one (version 3),
//! the format that the common world editors use, from the
//! [specification](https://github.com/SpongePowered/Schematic-Specification).
//! Blocks, block entities and entities are kept; biomes are not.
//!
//! ```no_run
//! use orewyn_shared::schematic::Schematic;
//!
//! # let bytes: &[u8] = &[];
//! let house = Schematic::read(bytes)?;
//! for (pos, block) in house.blocks().filter(|(_, b)| *b != "minecraft:air") {
//!     // Place `block` at `pos` once the host can set blocks.
//!     let _ = (pos, block);
//! }
//! # Ok::<(), orewyn_shared::schematic::Error>(())
//! ```

use alloc::string::String;
use alloc::vec::Vec;

use crate::world::BlockPos;

mod entities;
pub use entities::Entity;
mod write;

use crate::nbt::{self, Tag, gzip};

/// The most bytes a schematic inflates to.
pub const MAX_BYTES: usize = 64 << 20;

/// The most blocks a schematic or a structure holds.
pub const MAX_VOLUME: u64 = 1 << 22;

/// Why a schematic could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Error {
    /// The gzip wrapper or the deflate data is bad.
    Gzip(&'static str),
    /// The NBT is bad.
    Nbt(&'static str),
    /// A required field is missing or has the wrong type.
    Missing(&'static str),
    /// The schematic holds more than [`MAX_VOLUME`] blocks.
    TooLarge,
    /// The block data does not match the size or the palette.
    BadData(&'static str),
}

impl core::fmt::Display for Error {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        match self {
            Self::Gzip(why) | Self::Nbt(why) | Self::BadData(why) => {
                write!(f, "the schematic is not valid: {why}")
            }
            Self::Missing(field) => write!(f, "the schematic has no valid `{field}`"),
            Self::TooLarge => write!(f, "the schematic holds more than {MAX_VOLUME} blocks"),
        }
    }
}

impl core::error::Error for Error {}

impl From<nbt::Error> for Error {
    fn from(e: nbt::Error) -> Self {
        match e {
            nbt::Error::Gzip(why) => Self::Gzip(why),
            nbt::Error::Nbt(why) => Self::Nbt(why),
        }
    }
}

/// A block with data, such as a chest or a sign.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockEntity {
    /// Where it is, from the schematic's origin.
    pub pos: [i32; 3],
    /// Its type, such as `minecraft:chest`.
    pub id: String,
    /// Its data, as network NBT: a compound tag with no name.
    pub data: Vec<u8>,
}

/// An entity, such as a mob or an item frame.
#[derive(Debug, Clone, PartialEq)]
pub struct Entity {
    /// Where it is, from the schematic's origin.
    pub pos: [f64; 3],
    /// Its type, such as `minecraft:item_frame`.
    pub id: String,
    /// Its data without `id` and `Pos`, as network NBT: a compound tag with no name. The
    /// block that a hanging entity occupies is in `block_pos`, from the schematic's origin.
    pub data: Vec<u8>,
}

// ponytail: biomes are skipped. Upgrade path: read and write them when plugins can set biomes.
/// A schematic's size, offset, blocks, block entities and entities.
#[derive(Debug, Clone, PartialEq)]
pub struct Schematic {
    /// The size along x.
    pub width: u16,
    /// The size along y.
    pub height: u16,
    /// The size along z.
    pub length: u16,
    /// Where the schematic's origin sits from the point it was copied at.
    pub offset: [i32; 3],
    /// The Minecraft data version it was saved with.
    pub data_version: i32,
    /// Block states by palette index, such as `minecraft:oak_stairs[facing=east]`.
    pub palette: Vec<String>,
    /// A palette index for each block, `x` fastest, then `z`, then `y`.
    pub indices: Vec<u32>,
    /// The blocks with data. Version 2 files read as having none.
    pub block_entities: Vec<BlockEntity>,
    /// The entities.
    pub entities: Vec<Entity>,
}

impl Schematic {
    /// Reads a gzip-compressed schematic.
    ///
    /// # Errors
    /// [`Error`] names what is wrong; nothing is read in part.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        Self::from_nbt(&gzip::inflate(bytes, MAX_BYTES)?)
    }

    /// Reads an uncompressed schematic.
    ///
    /// # Errors
    /// [`Error`] names what is wrong.
    pub fn from_nbt(bytes: &[u8]) -> Result<Self, Error> {
        let root = nbt::read(bytes)?;
        let s = root.get("Schematic").unwrap_or(&root);
        let dim = |name| {
            let v = s.get(name).and_then(Tag::int).ok_or(Error::Missing(name))?;
            // A short read as unsigned, as the specification says.
            Ok::<u16, Error>(u16::from_ne_bytes(
                i16::try_from(v).unwrap_or(0).to_ne_bytes(),
            ))
        };
        let (width, height, length) = (dim("Width")?, dim("Height")?, dim("Length")?);
        let volume = u64::from(width) * u64::from(height) * u64::from(length);
        if volume > MAX_VOLUME {
            return Err(Error::TooLarge);
        }
        // Version 3 puts the palette and data in `Blocks`; version 2 at the top.
        let (palette, data) = match s.get("Blocks") {
            Some(b) => (b.get("Palette"), b.get("Data")),
            None => (s.get("Palette"), s.get("BlockData")),
        };
        let palette = read_palette(palette.ok_or(Error::Missing("Palette"))?)?;
        let Some(Tag::Bytes(data)) = data else {
            return Err(Error::Missing("Data"));
        };
        let indices = varints(data, usize::try_from(volume).unwrap_or(0), palette.len())?;
        let block_entities = match s.get("Blocks").and_then(|b| b.get("BlockEntities")) {
            Some(list) => write::read_block_entities(list)?,
            None => Vec::new(),
        };
        let entities = match s.get("Entities") {
            Some(list) => entities::read(list)?,
            None => Vec::new(),
        };
        let offset = match s.get("Offset") {
            Some(Tag::Ints(v)) if v.len() == 3 => [v[0], v[1], v[2]],
            _ => [0; 3],
        };
        let data_version = s.get("DataVersion").and_then(Tag::int).unwrap_or(0);
        Ok(Self {
            width,
            height,
            length,
            offset,
            data_version: i32::try_from(data_version).unwrap_or(0),
            palette,
            indices,
            block_entities,
            entities,
        })
    }

    /// The block state at `x`, `y`, `z` inside the schematic.
    #[must_use]
    pub fn block(&self, x: u16, y: u16, z: u16) -> Option<&str> {
        if x >= self.width || y >= self.height || z >= self.length {
            return None;
        }
        let (width, length) = (usize::from(self.width), usize::from(self.length));
        let index = usize::from(x) + usize::from(z) * width + usize::from(y) * width * length;
        let entry = self.indices.get(index)?;
        self.palette
            .get(usize::try_from(*entry).ok()?)
            .map(String::as_str)
    }

    /// Every block with its position from the schematic's origin, by `y`,
    /// then `z`, then `x`, x fastest. Add [`Schematic::offset`] and the
    /// paste point to place it.
    pub fn blocks(&self) -> impl Iterator<Item = (BlockPos, &str)> {
        let (w, l) = (
            usize::from(self.width).max(1),
            usize::from(self.length).max(1),
        );
        self.indices.iter().enumerate().filter_map(move |(i, p)| {
            let at = |v: usize| i32::try_from(v).unwrap_or(0);
            let pos = BlockPos::new(at(i % w), at(i / (w * l)), at(i / w % l));
            let block = self.palette.get(usize::try_from(*p).ok()?)?;
            Some((pos, block.as_str()))
        })
    }
}

fn read_palette(tag: &Tag) -> Result<Vec<String>, Error> {
    let Tag::Compound(entries) = tag else {
        return Err(Error::Missing("Palette"));
    };
    let mut palette = alloc::vec![String::new(); entries.len()];
    for (name, index) in entries {
        let slot = index
            .int()
            .and_then(|i| usize::try_from(i).ok())
            .and_then(|i| palette.get_mut(i))
            .ok_or(Error::BadData("a palette index outside the palette"))?;
        if !slot.is_empty() {
            return Err(Error::BadData("two palette entries share an index"));
        }
        slot.clone_from(name);
    }
    Ok(palette)
}

/// `count` varints, each below `palette`.
fn varints(data: &[u8], count: usize, palette: usize) -> Result<Vec<u32>, Error> {
    let mut out = Vec::with_capacity(count);
    let (mut value, mut shift) = (0u32, 0);
    for byte in data {
        if shift > 28 {
            return Err(Error::BadData("a varint longer than five bytes"));
        }
        value |= u32::from(byte & 0x7f) << shift;
        shift += 7;
        if byte & 0x80 == 0 {
            if usize::try_from(value).map_or(true, |v| v >= palette) {
                return Err(Error::BadData("a block index outside the palette"));
            }
            out.push(value);
            (value, shift) = (0, 0);
        }
    }
    if out.len() != count || shift != 0 {
        return Err(Error::BadData(
            "the block count is not width * height * length",
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests;
