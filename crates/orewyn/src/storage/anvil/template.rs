//! Structure templates, the gzip-compressed NBT that data packs ship and structure blocks
//! save. `ponytail:` an old `DataVersion` is not upgraded. Upgrade path: the upgrader.

use crate::storage::file::{MAX_DAT, read_within};
use std::path::Path;

use super::AnvilError;
use super::level::write_gzip_nbt;
use super::world::decode_gzip_nbt_within;
use crate::model::{MAX_STRUCTURE_SIDE, Structure, StructureBlock};
use crate::wire::{Encode as _, Nbt, NbtCompound, NbtList};

mod entities;
pub(super) mod from_json;
pub(super) mod json;

/// The longest name of a block or of a property, and its value.
const MAX_NAME: usize = 256;
/// The most properties of one state.
const MAX_PROPERTIES: usize = 32;
/// The most that a structure file decompresses to: a box of 48 blocks a side with block data is
/// well below.
const MAX_UNPACKED: usize = 8 * 1024 * 1024;

fn triple(tag: Option<&Nbt>) -> Option<[i32; 3]> {
    let Some(Nbt::List(list)) = tag else {
        return None;
    };
    match list.items() {
        [Nbt::Int(x), Nbt::Int(y), Nbt::Int(z)] => Some([*x, *y, *z]),
        _ => None,
    }
}

fn compounds(tag: Option<&Nbt>) -> impl Iterator<Item = &NbtCompound> {
    let items = match tag {
        Some(Nbt::List(list)) => list.items(),
        _ => &[],
    };
    items.iter().filter_map(|item| match item {
        Nbt::Compound(c) => Some(c),
        _ => None,
    })
}

/// A block state of the palette, under the keys of this or an older version.
fn state(entry: &NbtCompound) -> Option<(String, Vec<(String, String)>)> {
    let short = |text: &str| (text.len() <= MAX_NAME).then(|| text.to_owned());
    let name = short(entry.get("id").or_else(|| entry.get("Name"))?.as_str()?)?;
    let properties = match entry.get("properties").or_else(|| entry.get("Properties")) {
        Some(Nbt::Compound(c)) => c
            .iter()
            .take(MAX_PROPERTIES)
            .filter_map(|(k, v)| Some((short(k)?, short(v.as_str()?)?)))
            .collect(),
        _ => Vec::new(),
    };
    Some((name, properties))
}

fn parse(root: &NbtCompound) -> Option<Structure> {
    let size = triple(root.get("size"))?;
    if size.iter().any(|s| !(0..=MAX_STRUCTURE_SIDE).contains(s)) {
        return None;
    }
    // A structure with several palettes, as a shipwreck has, takes its first.
    let palette = match (root.get("palette"), root.get("palettes")) {
        (Some(palette), _) => Some(palette),
        (None, Some(Nbt::List(all))) => all.items().first(),
        (None, _) => None,
    };
    let palette: Vec<_> = compounds(palette).map(state).collect::<Option<_>>()?;
    // Each block is copied out of the palette, so a file may not list more than its box holds.
    let volume = size.iter().product::<i32>();
    if compounds(root.get("blocks")).count() > usize::try_from(volume).ok()? {
        return None;
    }
    let blocks = compounds(root.get("blocks")).map(|block| {
        let pos = triple(block.get("pos"))?;
        if (0..3).any(|i| !(0..size[i]).contains(&pos[i])) {
            return None;
        }
        let Some(Nbt::Int(index)) = block.get("state") else {
            return None;
        };
        let (name, properties) = palette.get(usize::try_from(*index).ok()?)?.clone();
        let nbt = match block.get("nbt") {
            Some(Nbt::Compound(c)) => {
                let mut bytes = Vec::new();
                c.encode(&mut bytes);
                Some(bytes)
            }
            _ => None,
        };
        Some(StructureBlock {
            pos,
            name,
            properties,
            nbt,
        })
    });
    let blocks = blocks.collect::<Option<_>>()?;
    let entities = entities::read(root)?;
    Some(Structure {
        size,
        blocks,
        entities,
    })
}

/// The structure of the file at `path`.
///
/// # Errors
///
/// The file cannot be read, or it is no structure of at most 48 blocks a side.
pub fn read_structure(path: &Path) -> Result<Structure, AnvilError> {
    let bytes = read_within(path, MAX_DAT).map_err(|e| AnvilError::io(path, e))?;
    parse_structure(&bytes, path)
}

/// The structure that the bytes of a structure file hold; `path` names them in an error.
///
/// # Errors
///
/// They are no structure of at most 48 blocks a side.
pub fn parse_structure(bytes: &[u8], path: &Path) -> Result<Structure, AnvilError> {
    structure(&decode_gzip_nbt_within(bytes, path, MAX_UNPACKED)?, path)
}

fn structure(root: &NbtCompound, path: &Path) -> Result<Structure, AnvilError> {
    parse(root).ok_or_else(|| AnvilError::corrupt(path.display().to_string(), "no structure"))
}

fn list(items: Vec<Nbt>) -> Nbt {
    // Each list holds one type of tag.
    Nbt::List(NbtList::new(items).unwrap_or_default())
}

fn ints(values: [i32; 3]) -> Nbt {
    list(values.into_iter().map(Nbt::Int).collect())
}

/// Writes the structure to `path` under the keys of vanilla.
///
/// # Errors
///
/// The file cannot be written.
pub fn write_structure(
    path: &Path,
    structure: &Structure,
    data_version: i32,
) -> Result<(), AnvilError> {
    write_gzip_nbt(path, &structure_nbt(structure, data_version))
}

/// The structure as the NBT of its file.
fn structure_nbt(structure: &Structure, data_version: i32) -> NbtCompound {
    let mut palette: Vec<(&str, &[(String, String)])> = Vec::new();
    let mut blocks = Vec::new();
    for block in &structure.blocks {
        let entry = (block.name.as_str(), block.properties.as_slice());
        let index = palette.iter().position(|p| *p == entry).unwrap_or_else(|| {
            palette.push(entry);
            palette.len() - 1
        });
        let mut c = NbtCompound::default()
            .with("pos", ints(block.pos))
            .with("state", Nbt::Int(i32::try_from(index).unwrap_or(0)));
        if let Some(bytes) = &block.nbt {
            c.insert("nbt", Nbt::Compound(super::items::decode(bytes)));
        }
        blocks.push(Nbt::Compound(c));
    }
    let palette = palette.into_iter().map(|(name, properties)| {
        let mut c = NbtCompound::default().with("id", Nbt::String(name.to_owned()));
        if !properties.is_empty() {
            let values = properties.iter().fold(NbtCompound::default(), |all, p| {
                all.with(p.0.clone(), Nbt::String(p.1.clone()))
            });
            c.insert("properties", Nbt::Compound(values));
        }
        Nbt::Compound(c)
    });
    NbtCompound::default()
        .with("size", ints(structure.size))
        .with("palette", list(palette.collect()))
        .with("blocks", list(blocks))
        .with("entities", entities::write(&structure.entities))
        .with("DataVersion", Nbt::Int(data_version))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_structure_may_not_list_more_blocks_than_its_box_holds() {
        let block = NbtCompound::default()
            .with("pos", ints([0; 3]))
            .with("state", Nbt::Int(0));
        let air = NbtCompound::default().with("id", Nbt::String("minecraft:air".to_owned()));
        let root = |count: usize| {
            NbtCompound::default()
                .with("size", ints([1; 3]))
                .with("palette", list(vec![Nbt::Compound(air.clone())]))
                .with("blocks", list(vec![Nbt::Compound(block.clone()); count]))
        };
        assert!(parse(&root(1)).is_some());
        assert!(parse(&root(2)).is_none());
    }

    #[test]
    fn a_structure_file_over_8_mebibytes_decompressed_is_refused() {
        let size = Nbt::List(NbtList::new(vec![Nbt::Int(0); 3]).unwrap());
        let empty = Nbt::List(NbtList::default());
        let root = NbtCompound::new()
            .with("size", size)
            .with("palette", empty.clone())
            .with("blocks", empty.clone())
            .with("entities", empty);
        let parse = |root: &NbtCompound| {
            let bytes = crate::storage::anvil::level::encode_gzip_nbt(root).unwrap();
            parse_structure(&bytes, Path::new("a.nbt"))
        };
        assert!(parse(&root).is_ok());
        let padded = root.with("padding", Nbt::ByteArray(vec![0; 9 << 20]));
        assert!(parse(&padded).is_err());
    }
}
