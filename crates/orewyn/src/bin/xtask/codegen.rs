//! `cargo xtask codegen`: check `schema/java/`, from which the build writes the packet codecs.

use anyhow::Result;
use orewyn_codegen::Current;

use crate::workspace_root;

pub fn run(_args: &[String]) -> Result<()> {
    if let Some(report) = orewyn_codegen::verify(&workspace_root(), &load_current()?)? {
        eprintln!(
            "note: {} not found; run `cargo xtask extract-data` to check packet IDs against it",
            report.display()
        );
    }
    eprintln!("the schema is valid");
    Ok(())
}

/// The schema for the version in `schema/java/version.toml`.
pub fn load_current() -> Result<Current> {
    orewyn_codegen::load(&workspace_root().join("schema/java"))
}
