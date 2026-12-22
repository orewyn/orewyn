//! The structure templates (`data/minecraft/structure/**.nbt`) of the server's inner jar,
//! which the data generator does not write, converted to JSON (ADR 0167). The generator crate
//! reads JSON only.
//!
//! Each file keeps `size`, `palettes` (block states as `name[key=value,...]`), `blocks`
//! (x, y, z and state index, flattened) and `nbt` (block index and block entity data).
//! Entities are dropped.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, ensure};
use loam_protocol::{Nbt, NbtCompound};
use serde_json::{Map, Value, json};

/// Extracts the templates of `jar` under `out` and converts each to JSON.
pub fn write(jar: &Path, out: &Path) -> Result<()> {
    fs::create_dir_all(out)?;
    let status = Command::new("jar")
        .current_dir(out)
        .arg("xf")
        .arg(jar)
        .arg("data/minecraft/structure")
        .status()
        .context("could not run `jar` (part of the JDK)")?;
    ensure!(status.success(), "`jar xf` failed with {status}");
    let mut files = Vec::new();
    collect(&out.join("data/minecraft/structure"), &mut files)?;
    ensure!(!files.is_empty(), "the jar holds no structure templates");
    for file in files {
        let nbt = loam_anvil::read_gzip_nbt(&file)?;
        let converted = convert(&nbt).with_context(|| format!("{}", file.display()))?;
        fs::write(file.with_extension("json"), converted.to_string())?;
        fs::remove_file(&file)?;
    }
    Ok(())
}

fn collect(dir: &Path, found: &mut Vec<PathBuf>) -> Result<()> {
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        if path.is_dir() {
            collect(&path, found)?;
        } else if path.extension().is_some_and(|e| e == "nbt") {
            found.push(path);
        }
    }
    found.sort();
    Ok(())
}

fn items<'a>(c: &'a NbtCompound, key: &str) -> &'a [Nbt] {
    match c.get(key) {
        Some(Nbt::List(list)) => list.items(),
        _ => &[],
    }
}

fn int(v: Option<&Nbt>) -> Result<i64> {
    match v {
        Some(Nbt::Int(n)) => Ok(i64::from(*n)),
        _ => anyhow::bail!("expected an int"),
    }
}

fn state(entry: &Nbt) -> Result<Value> {
    let entry = entry.as_compound().context("palette entry")?;
    let name = entry
        .get("id")
        .or_else(|| entry.get("Name"))
        .and_then(Nbt::as_str)
        .context("palette entry without a name")?;
    let mut properties: Vec<String> = entry
        .get("properties")
        .or_else(|| entry.get("Properties"))
        .and_then(Nbt::as_compound)
        .map(|p| {
            p.iter()
                .map(|(k, v)| format!("{k}={}", v.as_str().unwrap_or_default()))
                .collect()
        })
        .unwrap_or_default();
    properties.sort();
    Ok(Value::String(if properties.is_empty() {
        name.to_owned()
    } else {
        format!("{name}[{}]", properties.join(","))
    }))
}

fn convert(nbt: &NbtCompound) -> Result<Value> {
    let size = items(nbt, "size")
        .iter()
        .map(|n| int(Some(n)))
        .collect::<Result<Vec<_>>>()?;
    let palettes = if nbt.get("palettes").is_some() {
        items(nbt, "palettes")
            .iter()
            .map(|p| match p {
                Nbt::List(list) => list.items().iter().map(state).collect::<Result<Vec<_>>>(),
                _ => anyhow::bail!("expected a palette list"),
            })
            .collect::<Result<Vec<_>>>()?
    } else {
        vec![
            items(nbt, "palette")
                .iter()
                .map(state)
                .collect::<Result<_>>()?,
        ]
    };
    let (mut blocks, mut entities) = (Vec::new(), Vec::new());
    for (index, block) in items(nbt, "blocks").iter().enumerate() {
        let block = block.as_compound().context("block")?;
        for p in items(block, "pos") {
            blocks.push(int(Some(p))?);
        }
        blocks.push(int(block.get("state"))?);
        if let Some(data) = block.get("nbt") {
            entities.push(json!([index, value(data)]));
        }
    }
    Ok(json!({ "size": size, "palettes": palettes, "blocks": blocks, "nbt": entities }))
}

/// NBT as JSON. The number types are lost; the readers know them by key.
fn value(nbt: &Nbt) -> Value {
    match nbt {
        Nbt::Byte(n) => json!(n),
        Nbt::Short(n) => json!(n),
        Nbt::Int(n) => json!(n),
        Nbt::Long(n) => json!(n),
        Nbt::Float(n) => json!(n),
        Nbt::Double(n) => json!(n),
        Nbt::ByteArray(n) => json!(n),
        Nbt::String(s) => json!(s),
        Nbt::List(list) => Value::Array(list.items().iter().map(value).collect()),
        Nbt::Compound(c) => Value::Object(
            c.iter()
                .map(|(k, v)| (k.to_owned(), value(v)))
                .collect::<Map<_, _>>(),
        ),
        Nbt::IntArray(n) => json!(n),
        Nbt::LongArray(n) => json!(n),
    }
}
