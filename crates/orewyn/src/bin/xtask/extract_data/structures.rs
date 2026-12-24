//! The structure templates, which are resources inside the server jar, converted from
//! gzipped NBT to JSON so the generator needs no NBT reader
//! ([ADR 0211](../../../docs/adr/0211-structure-templates-are-extracted-as-json.md)).

use std::fs;
use std::io::Read;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, ensure};
use flate2::read::GzDecoder;
use orewyn::wire::{Nbt, NbtCompound};
use serde_json::{Map, Value};

use super::typed;

/// Where the templates sit inside the jar.
const RESOURCES: &str = "data/minecraft/structure";

/// Unpacks the templates of the server jar in `cache` and writes them under `out`.
pub fn run(cache: &Path, id: &str, out: &Path) -> Result<()> {
    let jar = cache.join(format!("versions/{id}/server-{id}.jar"));
    let scratch = cache.join(format!("structures-{id}"));
    if scratch.exists() {
        fs::remove_dir_all(&scratch)?;
    }
    fs::create_dir_all(&scratch)?;
    // ponytail: shells out to `jar` like `read_version_json`; use the `zip` crate if this grows.
    let status = Command::new("jar")
        .current_dir(&scratch)
        .arg("xf")
        .arg(fs::canonicalize(&jar).with_context(|| format!("finding {}", jar.display()))?)
        .arg(RESOURCES)
        .status()
        .context("could not run `jar` (part of the JDK)")?;
    ensure!(status.success(), "`jar xf` failed with {status}");
    convert_dir(&scratch.join(RESOURCES), &out.join(RESOURCES))
}

fn convert_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from).with_context(|| format!("reading {}", from.display()))? {
        let path = entry?.path();
        let Some(name) = path.file_name() else {
            continue;
        };
        if path.is_dir() {
            convert_dir(&path, &to.join(name))?;
        } else if path.extension().is_some_and(|e| e == "nbt") {
            let json = convert(&fs::read(&path)?)
                .with_context(|| format!("converting {}", path.display()))?;
            fs::write(to.join(name).with_extension("json"), json)?;
        }
    }
    Ok(())
}

/// A gzipped NBT file as JSON text.
fn convert(gzipped: &[u8]) -> Result<String> {
    let mut bytes = Vec::new();
    GzDecoder::new(gzipped).read_to_end(&mut bytes)?;
    let (_, root) = NbtCompound::decode_named(&mut bytes.as_slice())?;
    Ok(serde_json::to_string(&template(&root))?)
}

/// A template: the data of each block and entity keeps its tag types, which block entities
/// and placed entities need.
fn template(root: &NbtCompound) -> Value {
    let mut out = compound(root);
    for key in ["blocks", "entities"] {
        let Some(Nbt::List(list)) = root.get(key) else {
            continue;
        };
        for (at, entry) in list.items().iter().enumerate() {
            if let Some(nbt) = entry.as_compound().and_then(|e| e.get("nbt")) {
                out[key][at]["nbt"] = typed::value(nbt);
            }
        }
    }
    out
}

fn json(tag: &Nbt) -> Value {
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
        Nbt::List(list) => Value::Array(list.items().iter().map(json).collect()),
        Nbt::Compound(c) => compound(c),
    }
}

fn compound(tags: &NbtCompound) -> Value {
    Value::Object(
        tags.iter()
            .map(|(name, value)| (name.to_owned(), json(value)))
            .collect::<Map<_, _>>(),
    )
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::{Compression, write::GzEncoder};
    use orewyn::wire::NbtList;

    use super::*;

    #[test]
    fn a_gzipped_template_becomes_json_with_the_same_fields() {
        let size = NbtList::new(vec![Nbt::Int(1), Nbt::Int(2), Nbt::Int(3)]).unwrap();
        let root = NbtCompound::new().with("size", Nbt::List(size));
        let mut raw = Vec::new();
        root.encode_named("", &mut raw);
        let mut gz = GzEncoder::new(Vec::new(), Compression::default());
        gz.write_all(&raw).unwrap();
        let text = convert(&gz.finish().unwrap()).unwrap();
        assert_eq!(text, r#"{"size":[1,2,3]}"#);
    }

    #[test]
    fn the_data_of_a_template_entity_keeps_its_tag_types() {
        let nbt = NbtCompound::new().with("Small", Nbt::Byte(1));
        let entity = NbtCompound::new().with("nbt", Nbt::Compound(nbt));
        let entities = NbtList::new(vec![Nbt::Compound(entity)]).unwrap();
        let root = NbtCompound::new().with("entities", Nbt::List(entities));
        let out = template(&root);
        assert_eq!(
            out["entities"][0]["nbt"],
            serde_json::json!({ "compound": { "Small": { "byte": 1 } } })
        );
    }
}
