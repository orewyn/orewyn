//! `cargo xtask check`: each world of `wit/` has a feature of the same name in
//! `orewyn-shared`, and a module that binds it.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use orewyn::tools::witgen::model;

pub fn check(root: &Path) -> Result<()> {
    eprintln!("check: a guest module for each world");
    let read =
        |file: &str| fs::read_to_string(root.join(file)).with_context(|| format!("reading {file}"));
    let manifest: toml::Table = toml::from_str(&read("crates/orewyn-shared/Cargo.toml")?)?;
    let features = manifest.get("features").and_then(toml::Value::as_table);
    let modules = read("crates/orewyn-shared/src/guest/worlds.rs")?;
    for (name, _) in &model::load(&root.join("wit"))?.worlds {
        ensure!(
            features.is_some_and(|f| f.contains_key(name)),
            "crates/orewyn-shared/Cargo.toml needs the feature `{name}` for the world of that name"
        );
        ensure!(
            modules.contains(&format!("\"{name}\"")),
            "crates/orewyn-shared/src/guest/worlds.rs needs a module for the world `{name}`"
        );
    }
    Ok(())
}
