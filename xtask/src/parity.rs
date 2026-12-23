//! `cargo xtask parity`: the parity tests of `loam_storage::anvil` in a release build, for one
//! dimension or all and one reference set or all, over a sample or every recorded chunk.

use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::{flag_value, workspace_root};

/// The test modules of each `--set`, in the `it` binary of `loam-storage`. Without the flag all but `structures` run, which needs a recording
/// of its own.
const SETS: [(&str, &[&str]); 4] = [
    ("terrain", &["anvil_terrain_parity"]),
    (
        "features",
        &["anvil_features_parity", "anvil_block_entity_parity"],
    ),
    ("light", &["anvil_light_parity"]),
    (
        "structures",
        &[
            "anvil_structure_parity",
            "anvil_structure_terrain_parity",
            "anvil_village_parity",
            "anvil_temple_parity",
            "anvil_portal_parity",
        ],
    ),
];

pub fn run(args: &[String]) -> Result<()> {
    let set = flag_value(args, "--set");
    if set.is_some_and(|set| !SETS.iter().any(|(name, _)| *name == set)) {
        bail!("unknown set: terrain, features, light or structures");
    }
    let quick = args.iter().any(|a| a == "--quick");
    let full = args.iter().any(|a| a == "--full");
    if quick && full {
        bail!("--quick samples and --full compares every chunk: pick one");
    }
    let mut test = Command::new(env!("CARGO"));
    test.current_dir(workspace_root()).args([
        "test",
        "--release",
        "-p",
        "loam-storage",
        "--test",
        "it",
        "--",
    ]);
    let wanted = SETS.iter().filter(|(name, _)| match set {
        Some(set) => *name == set,
        None => *name != "structures",
    });
    for module in wanted.flat_map(|(_, modules)| *modules) {
        test.arg(format!("{module}::"));
    }
    test.arg("--nocapture");
    if let Some(dimension) = flag_value(args, "--dimension") {
        if !["overworld", "nether", "end"].contains(&dimension) {
            bail!("unknown dimension {dimension:?}: overworld, nether or end");
        }
        test.env("LOAM_PARITY_DIMENSION", dimension);
    }
    if quick {
        test.env("LOAM_PARITY_REQUIRE", "1");
    }
    if full {
        test.env("LOAM_PARITY_ALL", "1");
    }
    let status = test.status().context("running cargo test")?;
    if !status.success() {
        bail!("the parity check failed");
    }
    Ok(())
}
