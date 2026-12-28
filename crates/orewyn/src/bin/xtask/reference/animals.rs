//! The animals that vanilla places while it generates chunks, recorded with
//! `reference-chunks --entities` into `data/vanilla/<version>/reference-animals/<seed>/`.

use std::fs;
use std::path::Path;
use std::time::Duration;

use anyhow::{Context, Result};
use orewyn::storage::anvil::WorldFolder;

use super::server::Server;
use crate::files;

/// The seeds that the parity test reads.
const SEEDS: [i64; 3] = [1, 12345, -42];
/// A port of its own, so a chunk recording can run at the same time.
const EXTRA: &str = "server-port=25599\n";
/// Far from the spawn point, whose animals would walk before the freeze.
const AREA: &str = "forceload add 4096 4096 4351 4351";
const OVERWORLD: &str = "minecraft:overworld";

pub fn run(java: &str, jar: &Path, scratch: &Path, out: &Path) -> Result<()> {
    for seed in SEEDS {
        let dir = scratch.join(seed.to_string());
        files::remove_dir(&dir)?;
        let mut server = Server::start(java, jar, &dir, seed, EXTRA)?;
        // Frozen before the first chunk of the area, so that no animal takes a step.
        server.command("tick freeze")?;
        server.command(AREA)?;
        std::thread::sleep(Duration::from_secs(60));
        server.command("save-all flush")?;
        std::thread::sleep(Duration::from_secs(5));
        server.stop()?;
        let from = WorldFolder::new(dir.join("world")).dimension_dir(OVERWORLD)?;
        let to = WorldFolder::new(out.join(seed.to_string())).dimension_dir(OVERWORLD)?;
        for kind in ["region", "entities"] {
            copy(&from.join(kind), &to.join(kind))?;
        }
        eprintln!("recorded the animals of seed {seed}");
    }
    Ok(())
}

/// Copies the files of the folder `from` into `to`.
pub(super) fn copy(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from).with_context(|| format!("{}", from.display()))? {
        let entry = entry?;
        fs::copy(entry.path(), to.join(entry.file_name()))?;
    }
    Ok(())
}
