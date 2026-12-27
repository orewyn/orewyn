//! `cargo orewyn new`: copy a template.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result, ensure};

use crate::project;

/// Copies a template into `./<name>` and sets the plugin ID and crate name.
pub fn run(args: &[String]) -> Result<()> {
    let name = args.first().context(
        "usage: cargo orewyn new <name> [--template plugin|contract|provider|mob] [--no-skills]",
    )?;
    let template = args
        .iter()
        .position(|a| a == "--template")
        .and_then(|i| args.get(i + 1))
        .map_or("plugin", String::as_str);
    ensure!(
        matches!(template, "plugin" | "contract" | "provider" | "mob"),
        "unknown template {template:?}; use plugin, contract, provider or mob"
    );
    let root = templates_root()?;
    let from = root.join(template);
    let to = Path::new(name);
    ensure!(!to.exists(), "{} already exists", to.display());
    let krate = name.replace('_', "-");
    let id = format!("acme:{krate}");
    let checkout = root
        .parent()
        .map_or_else(String::new, |p| p.display().to_string());
    copy(
        &from,
        to,
        &[
            ("template-name", &krate),
            ("acme:template", &id),
            ("../../crates/", &format!("{checkout}/crates/")),
        ],
    )?;
    if !args.iter().any(|a| a == "--no-skills") {
        let checkout = root.parent().map(Path::to_path_buf).unwrap_or_default();
        let rev = crate::skills::rev_of(&checkout);
        crate::skills::install(&checkout, to, &rev)?;
    }
    eprintln!(
        "created {}. Next:\n  cd {name}\n  cargo orewyn build\n  cargo orewyn test",
        to.display()
    );
    Ok(())
}

/// The `templates/` folder: `OREWYN_TEMPLATES`, or the one of the checkout
/// that built this binary, because `cargo install` moves only the binary
/// ([ADR-0695](../../../../docs/adr/ADR-0695-cargo-orewyn-takes-the-templates-from-its-checkout.md)).
fn templates_root() -> Result<PathBuf> {
    if let Some(dir) = std::env::var_os("OREWYN_TEMPLATES") {
        return Ok(dir.into());
    }
    let dir = project::own_checkout().join("templates");
    ensure!(
        dir.is_dir(),
        "cannot find the templates at {}; set OREWYN_TEMPLATES to the templates/ folder of an orewyn checkout",
        dir.display()
    );
    Ok(dir)
}

fn copy(from: &Path, to: &Path, rules: &[(&str, &str)]) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let path = entry.path();
        let target = to.join(entry.file_name());
        let skip = matches!(entry.file_name().to_str(), Some("target" | "Cargo.lock"));
        if skip {
            continue;
        }
        if path.is_dir() {
            copy(&path, &target, rules)?;
        } else if let Ok(text) = fs::read_to_string(&path) {
            let text = rules
                .iter()
                .fold(text, |text, (from, to)| text.replace(from, to));
            fs::write(&target, text)?;
        } else {
            fs::copy(&path, &target)?;
        }
    }
    Ok(())
}
