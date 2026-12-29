//! Writing a version 3 schematic, and the block entities that both directions share.

use crate::world::BlockPos;
use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::{BlockEntity, Error, MAX_VOLUME, Schematic};
use crate::nbt::{self, Compound, Tag, gzip};

impl Schematic {
    /// A schematic of `size` (width, height, length) with the block state that `block` gives
    /// for each position, asked by `y`, then `z`, then `x`. Offset zero, no block entities
    /// and no entities.
    ///
    /// # Errors
    /// [`Error::TooLarge`] over [`MAX_VOLUME`] blocks.
    pub fn from_fn<'a>(
        size: [u16; 3],
        data_version: i32,
        mut block: impl FnMut(u16, u16, u16) -> &'a str,
    ) -> Result<Self, Error> {
        let [width, height, length] = size;
        let volume = u64::from(width) * u64::from(height) * u64::from(length);
        if volume > MAX_VOLUME {
            return Err(Error::TooLarge);
        }
        let mut known = BTreeMap::new();
        let mut palette = Vec::new();
        let mut indices = Vec::with_capacity(usize::try_from(volume).unwrap_or(0));
        for y in 0..height {
            for z in 0..length {
                for x in 0..width {
                    let name = block(x, y, z);
                    let next = u32::try_from(palette.len()).map_err(|_| Error::TooLarge)?;
                    indices.push(*known.entry(name).or_insert_with(|| {
                        palette.push(name.to_string());
                        next
                    }));
                }
            }
        }
        Ok(Self {
            width,
            height,
            length,
            offset: BlockPos::default(),
            data_version,
            palette,
            indices,
            block_entities: Vec::new(),
            entities: Vec::new(),
        })
    }

    /// The gzip-compressed version 3 file.
    ///
    /// # Errors
    /// [`Error::BadData`] when the indices do not match the size or the palette, and
    /// [`Error::Nbt`] for block entity or entity data that is not a compound.
    pub fn write(&self) -> Result<Vec<u8>, Error> {
        let volume = u64::from(self.width) * u64::from(self.height) * u64::from(self.length);
        if u64::try_from(self.indices.len()).ok() != Some(volume) {
            return Err(Error::BadData(
                "the block count is not width * height * length",
            ));
        }
        let mut data = Vec::with_capacity(self.indices.len());
        for &index in &self.indices {
            if usize::try_from(index).map_or(true, |i| i >= self.palette.len()) {
                return Err(Error::BadData("a block index outside the palette"));
            }
            varint(&mut data, index);
        }
        let entities = self.block_entities.iter().map(entity);
        let blocks = compound([
            ("Palette", palette_tag(&self.palette)?),
            ("Data", Tag::from_unsigned(&data)),
            (
                "BlockEntities",
                Tag::List(entities.collect::<Result<_, _>>()?),
            ),
        ]);
        // A short read as unsigned, as the specification says.
        let dim = |v: u16| Tag::Short(i16::from_ne_bytes(v.to_ne_bytes()));
        let entities = self.entities.iter().map(super::entities::write);
        let schematic = compound([
            ("Version", Tag::Int(3)),
            ("DataVersion", Tag::Int(self.data_version)),
            ("Width", dim(self.width)),
            ("Height", dim(self.height)),
            ("Length", dim(self.length)),
            (
                "Offset",
                Tag::IntArray(<[i32; 3]>::from(self.offset).to_vec()),
            ),
            ("Blocks", blocks),
            ("Entities", Tag::List(entities.collect::<Result<_, _>>()?)),
        ]);
        let root = Compound::from([("Schematic".to_string(), schematic)]);
        Ok(gzip::deflate(&nbt::write(&root)))
    }
}

pub(super) fn compound<const N: usize>(entries: [(&str, Tag); N]) -> Tag {
    Tag::Compound(entries.map(|(n, t)| (n.to_string(), t)).into())
}

fn palette_tag(palette: &[String]) -> Result<Tag, Error> {
    let entries = palette.iter().enumerate().map(|(i, name)| {
        let i = i32::try_from(i).map_err(|_| Error::TooLarge)?;
        Ok((name.clone(), Tag::Int(i)))
    });
    Ok(Tag::Compound(entries.collect::<Result<_, Error>>()?))
}

fn varint(out: &mut Vec<u8>, mut value: u32) {
    while value >= 0x80 {
        out.push(value.to_le_bytes()[0] | 0x80);
        value >>= 7;
    }
    out.push(value.to_le_bytes()[0]);
}

fn entity(e: &BlockEntity) -> Result<Tag, Error> {
    Ok(compound([
        ("Pos", Tag::IntArray(<[i32; 3]>::from(e.pos).to_vec())),
        ("Id", Tag::String(e.id.clone())),
        ("Data", Tag::Compound(nbt::read_unnamed(&e.data)?)),
    ]))
}

/// The `BlockEntities` list of a version 3 file.
pub(super) fn read_block_entities(list: &Tag) -> Result<Vec<BlockEntity>, Error> {
    let Tag::List(items) = list else {
        return Err(Error::Missing("BlockEntities"));
    };
    let one = |item: &Tag| {
        let Some(Tag::IntArray(pos)) = item.get("Pos") else {
            return Err(Error::Missing("Pos"));
        };
        let Ok(pos) = <[i32; 3]>::try_from(pos.as_slice()) else {
            return Err(Error::Missing("Pos"));
        };
        let Some(Tag::String(id)) = item.get("Id") else {
            return Err(Error::Missing("Id"));
        };
        let data = match item.get("Data") {
            Some(Tag::Compound(data)) => nbt::write_unnamed(data),
            _ => nbt::write_unnamed(&Compound::new()),
        };
        Ok(BlockEntity {
            pos: pos.into(),
            id: id.clone(),
            data,
        })
    };
    items.iter().map(one).collect()
}
