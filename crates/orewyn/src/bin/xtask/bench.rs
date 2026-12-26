//! `cargo xtask bench [--accept]`: every scenario at its full sizes.
//! `cargo xtask bench --gate`: the bench gate, run by hand
//! ([ADR-0208](../../docs/adr/ADR-0208-performance-does-not-block-merges.md)).

use std::process::Command;

use anyhow::{Result, ensure};

use crate::workspace_root;

/// Runs `orewyn-bench full`, passing `--accept` on, or the gate.
pub fn run(args: &[String]) -> Result<()> {
    if args.iter().any(|a| a == "--gate") {
        ensure!(args.len() == 1, "--gate takes no other option");
        return gate();
    }
    let status = Command::new(env!("CARGO"))
        .current_dir(workspace_root())
        .args([
            "run",
            "--quiet",
            "--profile",
            "bench",
            "--package",
            "orewyn",
            "--features",
            "bench",
            "--bin",
            "orewyn-bench",
            "--",
            "full",
        ])
        .args(args)
        .status()?;
    ensure!(status.success(), "the benchmark run failed");
    Ok(())
}

/// Builds the tool and the instance in one Cargo call, so that the crates they
/// share compile once, and runs the gate
/// ([ADR-0191](../../docs/adr/ADR-0191-the-gate-measures-a-lighter-build.md)).
fn gate() -> Result<()> {
    let root = workspace_root();
    let built = Command::new(env!("CARGO"))
        .current_dir(&root)
        .args(["build", "--quiet", "--profile", "gate"])
        .args(["-p", "orewyn", "--bin", "orewyn", "--bin", "orewyn-bench"])
        .args(["--features", "bench,metrics"])
        .args(["--target-dir", "target"])
        .status()?;
    ensure!(built.success(), "building the bench gate failed");
    let bin = |name: &str| {
        root.join("target/gate")
            .join(format!("{name}{}", std::env::consts::EXE_SUFFIX))
    };
    let status = Command::new(bin("orewyn-bench"))
        .current_dir(&root)
        .arg("gate")
        .env("OREWYN_SERVER_BIN", bin("orewyn"))
        .status()?;
    ensure!(status.success(), "the bench gate failed");
    Ok(())
}
