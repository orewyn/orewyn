//! `cargo xtask compare`: orewyn and the vanilla server side by side. It
//! writes the folder each vanilla run starts from, with the data pack of the
//! terrain reference set (orewyn does not place features yet), and runs
//! `orewyn-bench compare`.

use std::fs;
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

use crate::reference::{data_format, pack, target_version};
use crate::{flag_value, workspace_root};

/// The settings of the vanilla side; `orewyn-bench` appends the port, the
/// seed, the distances and the player limit.
const PROPERTIES: &str = "online-mode=false
generate-structures=false
difficulty=peaceful
gamemode=spectator
force-gamemode=true
pause-when-empty-seconds=-1
spawn-protection=0
max-tick-time=-1
white-list=false
enforce-whitelist=false
";

pub fn run(args: &[String]) -> Result<()> {
    if !args.iter().any(|a| a == "--accept-eula") {
        bail!(
            "the vanilla server needs the Minecraft EULA (https://aka.ms/MinecraftEULA); \
             pass --accept-eula to accept it"
        );
    }
    let root = workspace_root();
    let version = target_version(&root)?;
    let jar = root.join(".cache").join(format!("server-{version}.jar"));
    ensure!(
        jar.exists(),
        "{} not found: run `cargo xtask extract-data` first",
        jar.display()
    );
    let vanilla = root.join("data/vanilla").join(&version);
    let template = root.join(".cache").join(format!("compare-{version}"));
    if template.exists() {
        fs::remove_dir_all(&template)?;
    }
    pack::write(
        &template.join("world"),
        &vanilla.join("data"),
        data_format(&vanilla)?,
    )?;
    // The caller passed --accept-eula: the person running the task accepts the
    // Minecraft EULA for these local, throwaway servers.
    fs::write(template.join("eula.txt"), "eula=true\n")?;
    fs::write(
        template.join("server.properties"),
        format!(
            "{PROPERTIES}initial-enabled-packs=vanilla,file/{}\n",
            pack::NAME
        ),
    )?;
    let java = flag_value(args, "--java")
        .map(String::from)
        .or_else(|| std::env::var("JAVA").ok())
        .unwrap_or_else(|| "java".to_owned());
    let status = Command::new(env!("CARGO"))
        .current_dir(&root)
        .args(["run", "--quiet", "--profile", "bench", "-p", "orewyn"])
        .args(["--features", "bench", "--bin", "orewyn-bench"])
        .args(["--", "compare", "--java", &java])
        .arg("--jar")
        .arg(&jar)
        .arg("--template")
        .arg(&template)
        .args(args.iter().filter(|a| *a != "--accept-eula"))
        .status()
        .context("could not run orewyn-bench")?;
    ensure!(status.success(), "the comparison failed");
    Ok(())
}
