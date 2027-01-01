//! The structure templates, which are resources inside the server jar, converted from
//! gzipped NBT to JSON so the generator needs no NBT reader
//! ([ADR-0160](../../../docs/adr/ADR-0160-structure-templates-are-extracted-as-json.md)).

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;

use anyhow::{Context, Result};
use flate2::read::GzDecoder;
use orewyn_anvil::template_json;
use orewyn_model::wire::NbtCompound;
use serde_json::Value;
use zip::ZipArchive;

/// Where the templates sit inside the jar.
const RESOURCES: &str = "data/minecraft/structure";

/// Reads `version.json` from the outer server jar.
pub fn version_json(jar: &Path) -> Result<Value> {
    let mut entry = open(jar)?;
    let mut file = entry.by_name("version.json")?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    Ok(serde_json::from_slice(&bytes)?)
}

/// Reads the templates of the server jar in `cache` and writes them under `out`.
pub fn run(cache: &Path, id: &str, out: &Path) -> Result<()> {
    let mut jar = open(&cache.join(format!("versions/{id}/server-{id}.jar")))?;
    for index in 0..jar.len() {
        let mut file = jar.by_index(index)?;
        // `enclosed_name` is `None` for a name that leaves its folder.
        let Some(name) = file.enclosed_name() else {
            continue;
        };
        if !name.starts_with(RESOURCES) || name.extension().is_none_or(|e| e != "nbt") {
            continue;
        }
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        let json = convert(&bytes).with_context(|| format!("converting {}", name.display()))?;
        let to = out.join(&name).with_extension("json");
        fs::create_dir_all(to.parent().context("a template without a folder")?)?;
        fs::write(&to, json)?;
    }
    Ok(())
}

fn open(jar: &Path) -> Result<ZipArchive<File>> {
    let file = File::open(jar).with_context(|| format!("opening {}", jar.display()))?;
    ZipArchive::new(file).with_context(|| format!("reading {}", jar.display()))
}

/// A gzipped NBT file as JSON text.
fn convert(gzipped: &[u8]) -> Result<String> {
    let mut bytes = Vec::new();
    GzDecoder::new(gzipped).read_to_end(&mut bytes)?;
    let (_, root) = NbtCompound::decode_named(&mut bytes.as_slice())?;
    Ok(serde_json::to_string(&template_json(&root))?)
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use flate2::{Compression, write::GzEncoder};
    use orewyn_model::wire::{Nbt, NbtList};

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
}
