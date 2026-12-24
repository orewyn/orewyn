//! `cargo xtask reference-chunks --verify <world> [--dimension nether]`: open a world in the
//! vanilla server and load every chunk that one of its dimensions stores. The check passes when
//! the log has no warning or error.

use std::fs;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use orewyn::storage::anvil::WorldFolder;

use super::dimension::Dimension;
use super::server::Server;
use crate::files::copy_dir;

/// Not the port of a recording run, so that a check can run next to one. The later line wins.
const OWN_PORT: &str = "server-port=25599\n";

/// Copies `world` (so vanilla never changes it), starts the vanilla server on the copy,
/// forces every stored chunk to load and reports what the server logged.
pub fn run(
    java: &str,
    jar: &Path,
    scratch: &Path,
    world: &Path,
    dimension: Dimension,
) -> Result<()> {
    let chunks = WorldFolder::new(world)
        .dimension(dimension.id, false)?
        .chunks()
        .context("reading the region files of the world")?;
    if chunks.is_empty() {
        bail!("{} stores no {} chunks", world.display(), dimension.name);
    }
    if scratch.exists() {
        fs::remove_dir_all(scratch)?;
    }
    copy_dir(world, &scratch.join("world"))?;
    // The copy must not carry the lock of a running orewyn instance.
    let _ = fs::remove_file(scratch.join("world/session.lock"));
    eprintln!(
        "starting the vanilla server on a copy of {}",
        world.display()
    );
    let mut server = Server::start(java, jar, scratch, 0, OWN_PORT)?;
    for (x, z) in &chunks {
        server.command(&dimension.forceload((*x, *z), (*x, *z)))?;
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
