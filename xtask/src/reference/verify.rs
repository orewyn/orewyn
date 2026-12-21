//! `cargo xtask reference-chunks --verify <world>`: open a world in the vanilla server and
//! load every chunk it stores. The check passes when the log has no warning or error.

use std::fs;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use loam_anvil::WorldFolder;

use super::server::Server;

const OVERWORLD: &str = "minecraft:overworld";

/// Copies `world` (so vanilla never changes it), starts the vanilla server on the copy,
/// forces every stored chunk to load and reports what the server logged.
pub fn run(java: &str, jar: &Path, scratch: &Path, world: &Path) -> Result<()> {
    let chunks = WorldFolder::new(world)
        .dimension(OVERWORLD, false)?
        .chunks()
        .context("reading the region files of the world")?;
    if chunks.is_empty() {
        bail!("{} stores no overworld chunks", world.display());
    }
    if scratch.exists() {
        fs::remove_dir_all(scratch)?;
    }
    copy_dir(world, &scratch.join("world"))?;
    // The copy must not carry the lock of a running Loam instance.
    let _ = fs::remove_file(scratch.join("world/session.lock"));
    eprintln!(
        "starting the vanilla server on a copy of {}",
        world.display()
    );
    let mut server = Server::start(java, jar, scratch, 0, "")?;
    for (x, z) in &chunks {
        server.command(&format!("forceload add {} {}", x * 16, z * 16))?;
    }
    let wait = 20 + chunks.len() / 20;
    eprintln!("loading {} chunks, waiting {wait} s", chunks.len());
    std::thread::sleep(Duration::from_secs(u64::try_from(wait).unwrap_or(20)));
    let problems = server.problems();
    server.stop()?;
    if problems.is_empty() {
        eprintln!(
            "vanilla loaded {} chunks with no warning or error",
            chunks.len()
        );
        return Ok(());
    }
    for line in problems.iter().take(20) {
        eprintln!("{line}");
    }
    bail!(
        "the vanilla server logged {} warnings or errors",
        problems.len()
    )
}

fn copy_dir(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}
