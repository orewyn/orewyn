//! `cargo xtask codegen [--check]`: generate the packet codecs from `schema/java/`.

mod emit;
pub(crate) mod files;
mod schema;
mod ty;
mod verify;

use files::{list_rs, rustfmt};
use verify::{check_names, verify_against_report};

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use crate::workspace_root;

#[derive(Deserialize)]
struct VersionFile {
    protocol: u32,
    name: String,
    data_version: i32,
    data_pack_format: [u32; 2],
}

pub fn run(args: &[String]) -> Result<()> {
    let check = args.iter().any(|a| a == "--check");
    let root = workspace_root();
    let (files, version) = generate(&root)?;
    let version_path = root.join("crates/orewyn-model/src/version.rs");
    let out_dir = root.join("crates/orewyn-protocol/src/generated");
    if check {
        let mut stale = Vec::new();
        for (name, content) in &files {
            if fs::read_to_string(out_dir.join(name)).ok().as_deref() != Some(content.as_str()) {
                stale.push(name.clone());
            }
        }
        let existing: BTreeSet<String> = list_rs(&out_dir)?;
        stale.extend(existing.into_iter().filter(|f| !files.contains_key(f)));
        if fs::read_to_string(&version_path).ok().as_deref() != Some(version.as_str()) {
            stale.push("../../../orewyn-model/src/version.rs".to_owned());
        }
        ensure!(
            stale.is_empty(),
            "generated code is out of date: {stale:?}. Run `cargo xtask codegen`."
        );
        eprintln!("generated code is current");
    } else {
        fs::create_dir_all(&out_dir)?;
        if out_dir.exists() {
            fs::remove_dir_all(&out_dir)?;
        }
        for (name, content) in &files {
            let path = out_dir.join(name);
            fs::create_dir_all(path.parent().context("no parent")?)?;
            fs::write(path, content)?;
        }
        fs::write(&version_path, version)?;
        eprintln!("wrote {} files to {}", files.len(), out_dir.display());
    }
    Ok(())
}

/// The schema for the version in `schema/java/version.toml`.
pub struct Current {
    pub protocol: u32,
    pub version_name: String,
    pub data_version: i32,
    pub data_pack_format: [u32; 2],
    pub schema: schema::Schema,
}

pub fn load_current() -> Result<Current> {
    let dir = workspace_root().join("schema/java");
    let version: VersionFile =
        toml::from_str(&fs::read_to_string(dir.join("version.toml"))?).context("version.toml")?;
    let schema = schema::load(&dir, version.protocol)?;
    Ok(Current {
        protocol: version.protocol,
        version_name: version.name,
        data_version: version.data_version,
        data_pack_format: version.data_pack_format,
        schema,
    })
}

/// The generated files of `protocol/generated/`, by name, and `version.rs`, formatted.
fn generate(root: &Path) -> Result<(BTreeMap<String, String>, String)> {
    let Current {
        protocol,
        version_name,
        data_version,
        data_pack_format,
        schema,
    } = load_current()?;
    check_names(&schema)?;
    verify_against_report(root, &version_name, &schema)?;

    let states: Vec<&str> = schema::STATES
        .iter()
        .copied()
        .filter(|s| schema.packets.iter().any(|p| p.state == *s))
        .collect();
    let mut files = emit::files(&schema, &states);
    for content in files.values_mut() {
        *content = rustfmt(content)?;
    }
    let version = rustfmt(&emit::version_file(
        protocol,
        &version_name,
        data_version,
        data_pack_format,
    ))?;
    Ok((files, version))
}
