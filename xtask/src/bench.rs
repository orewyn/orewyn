//! `cargo xtask bench [--accept]`: every scenario at its full sizes.

use std::process::Command;

use anyhow::{Result, ensure};

use crate::workspace_root;

/// Runs `loam-bench full`, passing `--accept` on.
pub fn run(args: &[String]) -> Result<()> {
    let status = Command::new(env!("CARGO"))
        .current_dir(workspace_root())
        .args([
            "run",
            "--quiet",
            "--profile",
            "bench",
            "--package",
            "loam-bench",
            "--",
            "full",
        ])
        .args(args)
        .status()?;
    ensure!(status.success(), "the benchmark run failed");
    Ok(())
}
