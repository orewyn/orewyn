//! Reads a structure from the JSON that [`super::json::template_json`] writes, which is how
//! `extract-data` keeps the templates of vanilla.

use std::path::Path;

use serde_json::Value;

use super::super::AnvilError;
use crate::model::Structure;
use crate::wire::{Nbt, NbtCompound, NbtList};

/// A plain value, whose number is an int when it is whole.
fn plain(value: &Value) -> Option<Nbt> {
    Some(match value {
        Value::Number(n) => match n.as_i64() {
            Some(whole) => Nbt::Int(i32::try_from(whole).ok()?),
            None => Nbt::Double(n.as_f64()?),
        },
        Value::String(s) => Nbt::String(s.clone()),
        Value::Array(items) => list(items, plain)?,
        Value::Object(entries) => {
            let mut out = NbtCompound::new();
            for (name, value) in entries {
                // The data of blocks and entities keeps its tag types.
                let tag = if name == "nbt" {
                    typed(value)?
                } else {
                    plain(value)?
                };
                out.insert(name.as_str(), tag);
            }
            Nbt::Compound(out)
        }
        Value::Bool(_) | Value::Null => return None,
    })
}

fn list(items: &[Value], one: impl Fn(&Value) -> Option<Nbt>) -> Option<Nbt> {
    let items = items.iter().map(one).collect::<Option<Vec<_>>>()?;
    NbtList::new(items).ok().map(Nbt::List)
}

/// An object with the name of the tag type as its one key.
fn typed(value: &Value) -> Option<Nbt> {
    let (kind, value) = value.as_object()?.iter().next()?;
    let whole = || value.as_i64();
    let numbers = || value.as_array()?.iter().map(Value::as_i64).collect();
    Some(match kind.as_str() {
        "byte" => Nbt::Byte(i8::try_from(whole()?).ok()?),
        "short" => Nbt::Short(i16::try_from(whole()?).ok()?),
        "int" => Nbt::Int(i32::try_from(whole()?).ok()?),
        "long" => Nbt::Long(whole()?),
        #[allow(
            clippy::cast_possible_truncation,
            reason = "it was written from a float"
        )]
        "float" => Nbt::Float(value.as_f64()? as f32),
        "double" => Nbt::Double(value.as_f64()?),
        "string" => Nbt::String(value.as_str()?.to_owned()),
        "list" => list(value.as_array()?, typed)?,
        "compound" => {
            let mut out = NbtCompound::new();
            for (name, value) in value.as_object()? {
                out.insert(name.as_str(), typed(value)?);
            }
            Nbt::Compound(out)
        }
        "byte_array" => {
            let all: Option<Vec<i64>> = numbers();
            let all = all?.into_iter().map(|v| i8::try_from(v).ok());
            Nbt::ByteArray(all.collect::<Option<_>>()?)
        }
        "int_array" => {
            let all: Option<Vec<i64>> = numbers();
            let all = all?.into_iter().map(|v| i32::try_from(v).ok());
            Nbt::IntArray(all.collect::<Option<_>>()?)
        }
        "long_array" => Nbt::LongArray(numbers()?),
        _ => return None,
    })
}

/// The structure that `text` holds; `path` names it in an error.
///
/// # Errors
///
/// The text is no structure of at most 48 blocks a side.
pub fn parse_structure_json(text: &str, path: &Path) -> Result<Structure, AnvilError> {
    let bad = || AnvilError::corrupt(path.display().to_string(), "no structure");
    let json: Value = serde_json::from_str(text).map_err(|_| bad())?;
    let Some(Nbt::Compound(root)) = plain(&json) else {
        return Err(bad());
    };
    super::structure(&root, path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{StructureBlock, StructureEntity};

    #[test]
    fn a_structure_reads_back_from_its_json() {
        let mut data = Vec::new();
        let nbt = NbtCompound::new()
            .with("Small", Nbt::Byte(1))
            .with("Seeds", Nbt::LongArray(vec![7]))
            .with(
                "Pos",
                list(&[1.5.into(), 0.5.into(), 2.0.into()], plain).unwrap_or(Nbt::Byte(0)),
            );
        crate::wire::Encode::encode(&nbt, &mut data);
        let structure = Structure {
            size: [2, 1, 3],
            blocks: vec![StructureBlock {
                pos: [1, 0, 2],
                name: "minecraft:oak_log".to_owned(),
                properties: vec![("axis".to_owned(), "x".to_owned())],
                nbt: Some(data.clone()),
            }],
            entities: vec![StructureEntity {
                block: [1, 0, 2],
                nbt: data,
            }],
        };
        let text = super::super::json::structure_json(&structure, 4000);
        let read = parse_structure_json(&text, Path::new("a"));
        assert_eq!(
            read.ok()
                .map(|s| (s.blocks.len(), s.entities.len(), s.size)),
            Some((1, 1, [2, 1, 3]))
        );
    }
}
