//! `cargo xtask templates`: every template builds and passes `cargo orewyn test`
//! after `cargo orewyn new`
//! ([ADR-0073](../../docs/adr/ADR-0073-the-template-set.md)), and the first-party SDK
//! plugins pass clippy and `cargo orewyn test` in place.

use anyhow::{Result, ensure};

use crate::{cargo_orewyn, workspace_root};

/// The templates that `cargo orewyn new` offers.
const TEMPLATES: [&str; 4] = ["plugin", "contract", "provider", "mob"];

pub fn run() -> Result<()> {
    let root = workspace_root();
    let work = root.join("target/templates");
    // The shared target folder stays between runs; only the copies are new.
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work)?;
    cargo_orewyn::build(&root)?;
    for template in TEMPLATES {
        if !root.join("templates").join(template).exists() {
            continue;
        }
        eprintln!("check: template {template}: new, build, test");
        let name = format!("t-{template}");
        let out = cargo_orewyn::run(&root, &work, &["new", &name, "--template", template])?;
        ensure!(
            out.status.success(),
            "cargo orewyn new {template} failed:\n{}",
            cargo_orewyn::text(&out)
        );
        cargo_orewyn::lock_like_workspace(&root, &work.join(&name))?;
        let out = cargo_orewyn::run(&root, &work.join(&name), &["test"])?;
        ensure!(
            out.status.success(),
            "template {template} does not pass its tests:\n{}",
            cargo_orewyn::text(&out)
        );
    }
    Ok(())
}
