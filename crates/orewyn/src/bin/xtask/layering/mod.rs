//! The layering rules: of the modules of `orewyn`, read from their source, and of
//! the crates, read from their manifests.
//!
//! The rules are in code, not in prose, so a forbidden dependency fails
//! `cargo xtask check` ([ADR-0022](../../../docs/adr/ADR-0022-plugin-host-crate-layout.md)).

mod crates;
mod modules;
mod paths;
mod plugins;
mod rules;

use anyhow::{Result, bail};

use crate::workspace_root;

/// Runs every layering check.
pub fn run() -> Result<()> {
    eprintln!("check: layering");
    let root = workspace_root();
    let mut errors = crates::errors(&root)?;
    errors.extend(modules::errors(&root)?);
    errors.extend(plugins::errors(&root)?);
    if !errors.is_empty() {
        bail!("layering rules broken:\n  {}", errors.join("\n  "));
    }
    Ok(())
}
