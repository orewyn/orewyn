//! `cargo xtask replay <file> [--config <file>] [--full]`: runs a recording again
//! with no network and says whether every tick's output digest matches.

use std::process::Command;

use anyhow::{Result, bail, ensure};

use crate::workspace_root;

/// Runs `orewyn replay`, passing the arguments on.
pub fn run(args: &[String]) -> Result<()> {
    let Some((file, rest)) = args.split_first() else {
        bail!("usage: cargo xtask replay <file> [--config <file>] [--full]");
    };
    let status = Command::new(env!("CARGO"))
        .current_dir(workspace_root())
        .args([
            "run",
            "--quiet",
            "--package",
            "orewyn",
            "--bin",
            "orewyn",
            "--",
            "replay",
            file,
        ])
        .args(rest)
        .status()?;
    ensure!(
        status.success(),
        "the replay found a difference or did not run"
    );
    Ok(())
}
