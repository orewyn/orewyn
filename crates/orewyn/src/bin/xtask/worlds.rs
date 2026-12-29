//! `cargo xtask check`: each world of `wit/` has a feature of the same name in
//! `orewyn-shared`. The build script of that crate binds each world.

use std::fs;
use std::path::Path;

use anyhow::{Context, Result, ensure};
use orewyn::tools::witgen::model;

pub fn check(root: &Path) -> Result<()> {
    eprintln!("check: a guest module for each world");
    let file = "crates/orewyn-shared/Cargo.toml";
    let text = fs::read_to_string(root.join(file)).with_context(|| format!("reading {file}"))?;
    let manifest: toml::Table = toml::from_str(&text)?;
    let features = manifest.get("features").and_then(toml::Value::as_table);
    for (name, _) in &model::load(&root.join("wit"))?.worlds {
        ensure!(
            features.is_some_and(|f| f.contains_key(name)),
            "crates/orewyn-shared/Cargo.toml needs the feature `{name}` for the world of that name"
        );
    }
    Ok(())
}
