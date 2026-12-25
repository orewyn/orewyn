//! `cargo xtask behaviour-record`: run the circuit cases of `orewyn::vanilla::redstone` in the vanilla
//! server and commit what each watched block shows on each tick (ADR 0133).
//! `cargo xtask path-record` asks vanilla's mobs for paths, `cargo xtask ai-record`
//! plays goal and brain cases on vanilla's classes, and
//! `cargo xtask movement-record` does the same for the movement cases of a folder
//! that it is given, such as `tests/movement` of orewyn/assay (ADR 0640).
//! `cargo xtask combat-record` records melee fights (ADR 0220),
//! `cargo xtask food-record` hunger, eating and healing,
//! `cargo xtask anvil-record` what an anvil makes, and
//! `cargo xtask projectile-record` the flights of projectiles, and
//! `cargo xtask ray-record` what rays hit among blocks.

use std::fs;
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::extract_data::light::classpath;
use crate::reference::server::Server;
use crate::{flag_value, workspace_root};

/// A flat world keeps the air above y = -60 free for the circuits, and nothing pauses the
/// server while no player is on it.
const PROPERTIES: &str = "level-type=minecraft\\:flat\npause-when-empty-seconds=-1\n\
                          gamemode=creative\nlevel-seed=1\n";

/// Records the circuits, the block cases, the minecart rides and arrows on blocks.
pub fn run(args: &[String]) -> Result<()> {
    record(
        args,
        "BehaviourOracle",
        &[
            "crates/orewyn/tests/vanilla/redstone",
            "crates/orewyn/tests/vanilla/blocks",
            "crates/orewyn/tests/vanilla/minecart",
            "crates/orewyn/tests/vanilla/transfer",
            "crates/orewyn/tests/vanilla/arrows",
            "crates/orewyn/tests/vanilla/dripleaf",
            "crates/orewyn/tests/vanilla/daylight",
        ],
    )
}

/// Records falling blocks (ADR 0630).
pub fn falling(args: &[String]) -> Result<()> {
    record(args, "BehaviourOracle", &["crates/orewyn/tests/falling"])
}

/// Records what lightning does and where it lands (ADR i0878).
pub fn lightning(args: &[String]) -> Result<()> {
    record(
        args,
        "LightningOracle",
        &["crates/orewyn/tests/vanilla/lightning"],
    )
}

/// Records the flights of projectiles (ADR i0642).
pub fn projectile(args: &[String]) -> Result<()> {
    record(
        args,
        "ProjectileOracle",
        &["crates/orewyn/tests/vanilla/projectiles"],
    )
}

/// Records the paths that vanilla's mobs find (ADR 0219).
pub fn path(args: &[String]) -> Result<()> {
    record(args, "PathOracle", &["crates/orewyn/tests/path"])
}

/// Records what vanilla's clip says of rays among blocks. It needs no server, so no EULA.
pub fn rays(args: &[String]) -> Result<()> {
    let root = workspace_root();
    let version = flag_value(args, "--version").map_or_else(
        || crate::reference::target_version(&root),
        |v| Ok(v.to_owned()),
    )?;
    let java = flag_value(args, "--java")
        .map(String::from)
        .or_else(|| std::env::var("JAVA").ok())
        .unwrap_or_else(|| "java".to_owned());
    let tests = root.join("crates/orewyn/tests/rays");
    let status = Command::new(&java)
        .arg("-cp")
        .arg(classpath(&root.join(".cache"), &version)?)
        .arg(root.join("crates/orewyn/java/RayOracle.java"))
        .arg(tests.join("cases.json"))
        .arg(tests.join("recording.json"))
        .arg(&version)
        .status()
        .with_context(|| format!("running {java}"))?;
    if !status.success() {
        bail!("RayOracle failed: {status}");
    }
    Ok(())
}

/// Records what vanilla's goal selector and brain do (ADR i0205).
pub fn ai(args: &[String]) -> Result<()> {
    record(args, "AiOracle", &["crates/orewyn-shared/tests/ai"])
}

/// Records melee fights of the combat rules (ADR 0220).
pub fn combat(args: &[String]) -> Result<()> {
    record(
        args,
        "CombatOracle",
        &["crates/orewyn/tests/vanilla/combat"],
    )
}

/// Records what an anvil makes of two inputs (ADR i1222).
pub fn anvil(args: &[String]) -> Result<()> {
    record(args, "AnvilOracle", &["crates/orewyn/tests/vanilla/anvil"])
}

/// Records hunger, eating and healing on each difficulty.
pub fn food(args: &[String]) -> Result<()> {
    record(args, "FoodOracle", &["crates/orewyn/tests/vanilla/food"])
}

/// Records the walks of a vanilla player.
pub fn movement(args: &[String]) -> Result<()> {
    let dir = flag_value(args, "--dir")
        .context("usage: cargo xtask movement-record --accept-eula --dir <folder with cases/>")?;
    // An absolute path replaces the root that `record` joins it to.
    let dir = std::path::absolute(dir)?.display().to_string();
    record(args, "MovementOracle", &[&dir])
}

/// Runs an oracle of `crates/orewyn/java` on test directories: it plays the `cases` of each and writes
/// its `recordings`. The movement, combat and food oracles take one directory, as its `cases`
/// and `recordings`.
fn record(args: &[String], oracle: &str, tests: &[&str]) -> Result<()> {
    if !args.iter().any(|a| a == "--accept-eula") {
        bail!(
            "the vanilla server needs the Minecraft EULA (https://aka.ms/MinecraftEULA); \
             pass --accept-eula to accept it"
        );
    }
    let root = workspace_root();
    let version = flag_value(args, "--version").map_or_else(
        || crate::reference::target_version(&root),
        |v| Ok(v.to_owned()),
    )?;
    let java = flag_value(args, "--java")
        .map(String::from)
        .or_else(|| std::env::var("JAVA").ok())
        .unwrap_or_else(|| "java".to_owned());
    let tests: Vec<_> = tests.iter().map(|t| root.join(t)).collect();
    // The path and AI oracles read one file of cases and write one recording.
    let one_file = matches!(oracle, "PathOracle" | "AiOracle");
    if !one_file {
        for t in &tests {
            fs::create_dir_all(t.join("recordings"))?;
        }
    }
    let cache = root.join(".cache");
    let dir = cache.join(format!("{oracle}-{version}"));
    // A fresh world: nothing of an earlier run is left.
    if dir.exists() {
        fs::remove_dir_all(&dir).with_context(|| format!("removing {}", dir.display()))?;
    }
    let mut command = Command::new(&java);
    command
        .args(["--add-opens", "java.base/java.lang=ALL-UNNAMED", "-cp"])
        .arg(classpath(&cache, &version)?)
        .arg(root.join(format!("crates/orewyn/java/{oracle}.java")));
    if let [only] = tests.as_slice()
        && one_file
    {
        command
            .arg(only.join("cases.json"))
            .arg(only.join("recording.json"));
    } else if let [only] = tests.as_slice()
        && oracle != "BehaviourOracle"
    {
        command.arg(only.join("cases")).arg(only.join("recordings"));
    } else {
        command.args(&tests);
    }
    command.arg(&version);
    Server::launch(command, &dir, 0, PROPERTIES)?.wait()
}
