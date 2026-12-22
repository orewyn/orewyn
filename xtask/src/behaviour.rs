//! `cargo xtask behaviour-record`: run the circuit cases of `loam_vanilla::redstone` in the vanilla
//! server and commit what each watched block shows on each tick (ADR 0133).

use std::fs;
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::extract_data::light::classpath;
use crate::reference::server::Server;
use crate::{flag_value, workspace_root};

/// A flat world keeps the air above y = -60 free for the circuits, and nothing pauses the
/// server while no player is on it.
const PROPERTIES: &str = "level-type=minecraft\\:flat\npause-when-empty-seconds=-1\n";

pub fn run(args: &[String]) -> Result<()> {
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
    let tests = root.join("crates/loam-vanilla/tests/redstone");
    let recordings = tests.join("recordings");
    fs::create_dir_all(&recordings)?;
    let cache = root.join(".cache");
    let dir = cache.join(format!("behaviour-{version}"));
    // A fresh world: nothing of an earlier run is left.
    if dir.exists() {
        fs::remove_dir_all(&dir).with_context(|| format!("removing {}", dir.display()))?;
    }
    let mut command = Command::new(&java);
    command
        .args(["--add-opens", "java.base/java.lang=ALL-UNNAMED", "-cp"])
        .arg(classpath(&cache, &version)?)
        .arg(root.join("xtask/java/BehaviourOracle.java"))
        .arg(tests.join("cases"))
        .arg(&recordings)
        .arg(&version);
    Server::launch(command, &dir, 0, PROPERTIES)?.wait()
}
