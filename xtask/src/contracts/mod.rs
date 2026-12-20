//! `cargo xtask contracts [--check]`: generate the contract code from `wit/`.
//!
//! Output: for each contract one Rust trait, a guard, an adapter and a proxy
//! in `crates/loam-contracts/src/generated/`, and the guest bindings of
//! each world in `crates/loam-guest/src/generated/`
//! ([ADR 0028](../../../docs/adr/0028-contract-generator-output.md)).

mod emit;
mod guest;
mod model;
mod ty;

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};

use crate::codegen::files::{list_rs, rustfmt};
use crate::workspace_root;

pub fn run(args: &[String]) -> Result<()> {
    let check = args.iter().any(|a| a == "--check");
    let root = workspace_root();
    let mut wit = model::load(&root.join("wit"))?;
    let mut contracts = BTreeMap::new();
    for c in &wit.contracts {
        contracts.insert(format!("{}.rs", c.module), rustfmt(&emit::contract(c))?);
    }
    contracts.insert("mod.rs".to_owned(), rustfmt(&emit::module(&wit.contracts))?);
    let guest = guest::files(&mut wit)?;
    verify_guest_features(&root, &wit)?;
    let targets = [
        (root.join("crates/loam-contracts/src/generated"), contracts),
        (root.join("crates/loam-guest/src/generated"), guest),
    ];
    for (dir, files) in &targets {
        if check {
            check_dir(dir, files)?;
        } else {
            write_dir(dir, files)?;
        }
    }
    eprintln!(
        "{}",
        if check {
            "contracts are current"
        } else {
            "wrote contracts and guest bindings"
        }
    );
    Ok(())
}

/// Formats with rustfmt when the text parses; the guest bindings are
/// large and rustfmt can give up on them, so fall back to the raw text.
pub fn rustfmt_or_raw(text: &str) -> String {
    rustfmt(text).unwrap_or_else(|_| text.to_owned())
}

fn check_dir(dir: &Path, files: &BTreeMap<String, String>) -> Result<()> {
    let mut stale: Vec<String> = files
        .iter()
        .filter(|(n, c)| fs::read_to_string(dir.join(n)).ok().as_deref() != Some(c.as_str()))
        .map(|(n, _)| n.clone())
        .collect();
    stale.extend(list_rs(dir)?.into_iter().filter(|f| !files.contains_key(f)));
    ensure!(
        stale.is_empty(),
        "{} is out of date: {stale:?}. Run `cargo xtask contracts`.",
        dir.display()
    );
    Ok(())
}

fn write_dir(dir: &Path, files: &BTreeMap<String, String>) -> Result<()> {
    if dir.exists() {
        fs::remove_dir_all(dir)?;
    }
    fs::create_dir_all(dir)?;
    for (name, content) in files {
        fs::write(dir.join(name), content).with_context(|| name.clone())?;
    }
    Ok(())
}

/// Each world needs a feature of the same name in `loam-guest`.
fn verify_guest_features(root: &Path, wit: &model::Wit) -> Result<()> {
    let manifest = fs::read_to_string(root.join("crates/loam-guest/Cargo.toml"))?;
    let doc: toml::Table = toml::from_str(&manifest)?;
    let features = doc.get("features").and_then(toml::Value::as_table);
    for (name, _) in &wit.worlds {
        ensure!(
            features.is_some_and(|f| f.contains_key(name)),
            "crates/loam-guest/Cargo.toml needs the feature `{name}` for the world of that name"
        );
    }
    Ok(())
}
