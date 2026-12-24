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
}

pub fn run(args: &[String]) -> Result<()> {
    let check = args.iter().any(|a| a == "--check");
    let root = workspace_root();
    let files = generate(&root)?;
    let out_dir = root.join("crates/orewyn/src/protocol/generated");
    if check {
        let mut stale = Vec::new();
        for (name, content) in &files {
            if fs::read_to_string(out_dir.join(name)).ok().as_deref() != Some(content.as_str()) {
                stale.push(name.clone());
            }
        }
        let existing: BTreeSet<String> = list_rs(&out_dir)?;
        stale.extend(existing.into_iter().filter(|f| !files.contains_key(f)));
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
        eprintln!("wrote {} files to {}", files.len(), out_dir.display());
    }
    Ok(())
}

/// The schema for the version in `schema/java/version.toml`.
pub struct Current {
    pub protocol: u32,
    pub version_name: String,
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
        schema,
    })
}

/// The generated files, by name, formatted.
fn generate(root: &Path) -> Result<BTreeMap<String, String>> {
    let Current {
        protocol,
        version_name,
        schema,
    } = load_current()?;
    let version = VersionFile {
        protocol,
        name: version_name,
    };
    check_names(&schema)?;
    verify_against_report(root, &version.name, &schema)?;

    let states: Vec<&str> = schema::STATES
        .iter()
        .copied()
        .filter(|s| schema.packets.iter().any(|p| p.state == *s))
        .collect();
    let mut files = emit::files(&schema, version.protocol, &version.name, &states);
    for content in files.values_mut() {
        *content = rustfmt(content)?;
    }
    Ok(files)
}
