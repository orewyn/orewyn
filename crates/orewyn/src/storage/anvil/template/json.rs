//! A structure template as the JSON that the generator reads
//! ([ADR 0211](../../../../../../docs/adr/0211-structure-templates-are-extracted-as-json.md)):
//! `extract-data` writes vanilla's templates so, and those of data packs are converted on the
//! way in.

use std::path::Path;

use serde_json::{Map, Value, json};

use super::super::AnvilError;
use super::super::world::decode_gzip_nbt_within;
use crate::model::Structure;
use crate::wire::{Nbt, NbtCompound};

/// One value as typed JSON, which keeps the tag types and which
/// `orewyn_shared::world::Tag::from_json` reads: an object with the type name as its one key,
/// such as `{"long": 5}`.
fn typed(tag: &Nbt) -> Value {
    match tag {
        Nbt::Byte(v) => json!({ "byte": v }),
        Nbt::Short(v) => json!({ "short": v }),
        Nbt::Int(v) => json!({ "int": v }),
        Nbt::Long(v) => json!({ "long": v }),
        Nbt::Float(v) => json!({ "float": v }),
        Nbt::Double(v) => json!({ "double": v }),
        Nbt::ByteArray(v) => json!({ "byte_array": v }),
        Nbt::String(v) => json!({ "string": v }),
        Nbt::List(list) => json!({ "list": list.items().iter().map(typed).collect::<Vec<_>>() }),
        Nbt::Compound(c) => json!({ "compound": typed_entries(c) }),
        Nbt::IntArray(v) => json!({ "int_array": v }),
        Nbt::LongArray(v) => json!({ "long_array": v }),
    }
}

/// The entries of a compound, each value as typed JSON.
#[must_use]
pub fn typed_entries(compound: &NbtCompound) -> Value {
    Value::Object(
        compound
            .iter()
            .map(|(name, tag)| (name.to_owned(), typed(tag)))
            .collect::<Map<_, _>>(),
    )
}

fn plain(tag: &Nbt) -> Value {
    match tag {
        Nbt::Byte(v) => Value::from(*v),
        Nbt::Short(v) => Value::from(*v),
        Nbt::Int(v) => Value::from(*v),
        Nbt::Long(v) => Value::from(*v),
        Nbt::Float(v) => Value::from(*v),
        Nbt::Double(v) => Value::from(*v),
        Nbt::String(v) => Value::from(v.as_str()),
        Nbt::ByteArray(v) => Value::from(v.clone()),
        Nbt::IntArray(v) => Value::from(v.clone()),
        Nbt::LongArray(v) => Value::from(v.clone()),
        Nbt::List(list) => Value::Array(list.items().iter().map(plain).collect()),
        Nbt::Compound(c) => plain_entries(c),
    }
}

fn plain_entries(tags: &NbtCompound) -> Value {
    Value::Object(
        tags.iter()
            .map(|(name, value)| (name.to_owned(), plain(value)))
            .collect::<Map<_, _>>(),
    )
}

/// A template: the data of each block and entity keeps its tag types, which block entities
/// and placed entities need.
#[must_use]
pub fn template_json(root: &NbtCompound) -> Value {
    let mut out = plain_entries(root);
    for key in ["blocks", "entities"] {
        let Some(Nbt::List(list)) = root.get(key) else {
            continue;
        };
        for (at, entry) in list.items().iter().enumerate() {
            if let Some(nbt) = entry.as_compound().and_then(|e| e.get("nbt")) {
                out[key][at]["nbt"] = typed(nbt);
            }
        }
    }
    out
}

/// The most decompressed bytes of a structure file of a pack: a box of 48 blocks a side with
/// block data is well below.
const MAX_PACKED: usize = 8 * 1024 * 1024;
/// The most variants of the blocks, and the most jigsaws, of a structure of a pack. Vanilla's
/// templates stay far below; one press on the tick walks every pair of jigsaws.
const MAX_PALETTES: usize = 16;
const MAX_JIGSAWS: usize = 256;

/// What a generator reads of a template, so that nothing else of a file costs memory.
fn read_keys(root: &NbtCompound) -> NbtCompound {
    let mut out = NbtCompound::new();
    let palette = if root.get("palette").is_some() {
        "palette"
    } else {
        "palettes"
    };
    for key in ["size", palette, "blocks", "entities"] {
        if let Some(tag) = root.get(key) {
            out.insert(key, tag.clone());
        }
    }
    out
}

/// The JSON of the structure file that `bytes` hold; `path` names them in an error.
///
/// # Errors
///
/// They are no structure that [`super::parse_structure`] takes, or one with more variants or
/// jigsaws than a pack may have.
pub fn structure_file_json(bytes: &[u8], path: &Path) -> Result<String, AnvilError> {
    let root = decode_gzip_nbt_within(bytes, path, MAX_PACKED)?;
    let structure = super::structure(&root, path)?;
    let jigsaws = structure
        .blocks
        .iter()
        .filter(|b| b.name == "minecraft:jigsaw");
    let palettes = match root.get("palettes") {
        Some(Nbt::List(all)) => all.items().len(),
        _ => 0,
    };
    if jigsaws.count() > MAX_JIGSAWS || palettes > MAX_PALETTES {
        let what = path.display().to_string();
        return Err(AnvilError::corrupt(what, "too many jigsaws or palettes"));
    }
    Ok(template_json(&read_keys(&root)).to_string())
}

/// The JSON of a structure that is held in memory.
#[must_use]
pub fn structure_json(structure: &Structure, data_version: i32) -> String {
    template_json(&super::structure_nbt(structure, data_version)).to_string()
}

#[cfg(test)]
mod tests {
    use std::io::Write as _;

    use flate2::{Compression, write::GzEncoder};

    use super::*;
    use crate::wire::NbtList;

    #[test]
    fn the_data_of_a_template_entity_keeps_its_tag_types() {
        let nbt = NbtCompound::new().with("Small", Nbt::Byte(1));
        let entity = NbtCompound::new().with("nbt", Nbt::Compound(nbt));
        let entities = NbtList::new(vec![Nbt::Compound(entity)]).unwrap_or_default();
        let root = NbtCompound::new().with("entities", Nbt::List(entities));
        assert_eq!(
            template_json(&root)["entities"][0]["nbt"],
            json!({ "compound": { "Small": { "byte": 1 } } })
        );
    }

    #[test]
    fn a_pack_structure_with_too_many_palettes_is_refused() {
        let empty = || Nbt::List(NbtList::default());
        let size = NbtList::new(vec![Nbt::Int(1); 3]).unwrap_or_default();
        let file = |palettes: usize| {
            let all = NbtList::new(vec![empty(); palettes]).unwrap_or_default();
            let root = NbtCompound::new()
                .with("size", Nbt::List(size.clone()))
                .with("palettes", Nbt::List(all))
                .with("blocks", empty())
                .with("entities", empty());
            let mut raw = Vec::new();
            root.encode_named("", &mut raw);
            let mut gz = GzEncoder::new(Vec::new(), Compression::default());
            let written = gz.write_all(&raw).and_then(|()| gz.finish());
            structure_file_json(&written.unwrap_or_default(), Path::new("p.nbt"))
        };
        assert!(file(MAX_PALETTES).is_ok());
        assert!(file(MAX_PALETTES + 1).is_err());
    }
}
