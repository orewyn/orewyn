//! `cargo xtask parity`: the parity tests of `loam-anvil` in a release build, for one
//! dimension or all, over a sample or every recorded chunk.

use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::{flag_value, workspace_root};

pub fn run(args: &[String]) -> Result<()> {
    let mut test = Command::new(env!("CARGO"));
    test.current_dir(workspace_root()).args([
        "test",
        "--release",
        "-p",
        "loam-anvil",
        "--test",
        "terrain_parity",
    ]);
    // ponytail: the features set is checked only for the End, the one dimension whose features
    // are all ported. Upgrade path: every dimension once their features are.
    if flag_value(args, "--dimension") == Some("end") {
        test.args(["--test", "features_parity", "--test", "light_parity"]);
    }
    test.args(["--", "--nocapture"]);
    if let Some(dimension) = flag_value(args, "--dimension") {
        if !["overworld", "nether", "end"].contains(&dimension) {
            bail!("unknown dimension {dimension:?}: overworld, nether or end");
        }
        test.env("LOAM_PARITY_DIMENSION", dimension);
    }
    if args.iter().any(|a| a == "--full") {
        test.env("LOAM_PARITY_ALL", "1");
    }
    let status = test.status().context("running cargo test")?;
    if !status.success() {
        bail!("the parity check failed");
    }
    Ok(())
}
