//! `cargo xtask templates`: every template builds and passes `cargo loam test`
//! after `cargo loam new`, and the broken example fails the way it should
//! ([ADR 0092](../../docs/adr/0092-templates.md)).

use std::path::Path;

use anyhow::{Result, bail, ensure};

use crate::{cargo_loam, workspace_root};

/// The templates that `cargo loam new` offers.
const TEMPLATES: [&str; 4] = ["extension", "contract", "scoped", "foundation"];

pub fn run() -> Result<()> {
    let root = workspace_root();
    let work = root.join("target/templates");
    // The shared target folder stays between runs; only the copies are new.
    let _ = std::fs::remove_dir_all(&work);
    std::fs::create_dir_all(&work)?;
    cargo_loam::build(&root)?;
    for template in TEMPLATES {
        if !root.join("templates").join(template).exists() {
            continue;
        }
        eprintln!("check: template {template}: new, build, test");
        let name = format!("t-{template}");
        let out = cargo_loam::run(&root, &work, &["new", &name, "--template", template])?;
        ensure!(
            out.status.success(),
            "cargo loam new {template} failed:\n{}",
            cargo_loam::text(&out)
        );
        let out = cargo_loam::run(&root, &work.join(&name), &["test"])?;
        ensure!(
            out.status.success(),
            "template {template} does not pass its tests:\n{}",
            cargo_loam::text(&out)
        );
    }
    wrong_scope(&root, &work)
}

/// The broken example must fail, and the message must say the declaration is wrong.
fn wrong_scope(root: &Path, work: &Path) -> Result<()> {
    let from = root.join("templates/tests/wrong-scope");
    if !from.exists() {
        return Ok(());
    }
    eprintln!("check: template wrong-scope fails with \"the declaration is wrong\"");
    let to = work.join("wrong-scope");
    cargo_loam::copy_wrong_scope(root, &to)?;
    let out = cargo_loam::run(root, &to, &["test"])?;
    let all = cargo_loam::text(&out);
    if out.status.success() {
        bail!("the wrong-scope example passed; the scope comparison does not work");
    }
    ensure!(
        all.contains("the declaration is wrong"),
        "wrong-scope failed, but not with the expected message:\n{all}"
    );
    Ok(())
}
