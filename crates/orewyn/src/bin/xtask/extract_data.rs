//! `cargo xtask extract-data`: `orewyn::extract` on the checkout.

use anyhow::Result;

use crate::{flag_value, workspace_root};

pub(crate) fn run(args: &[String]) -> Result<()> {
    let root = workspace_root();
    let java = orewyn::extract::java_command(flag_value(args, "--java"));
    let out = orewyn::extract::extract(&orewyn::extract::Request {
        version: flag_value(args, "--version"),
        java: &java,
        cache: &root.join(".cache"),
        data: &root.join("data/vanilla"),
        progress: &|step| eprintln!("{step}"),
    })?;
    eprintln!("wrote {}", out.display());
    Ok(())
}
