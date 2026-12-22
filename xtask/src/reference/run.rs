//! One run of the vanilla server that pre-generates a set of chunks.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use loam_anvil::WorldFolder;
use loam_protocol::Nbt;

use super::pack;
use super::plan::Batch;
use super::server::Server;

/// How long one batch may take to reach `full`.
const BATCH_TIMEOUT: Duration = Duration::from_mins(30);
const OVERWORLD: &str = "minecraft:overworld";

/// The two reference sets ([parity](../../../docs/design/parity.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Set {
    /// Every biome's feature list is empty; carvers stay.
    Terrain,
    /// The vanilla data, features included.
    Features,
}

impl Set {
    pub const ALL: [Self; 2] = [Self::Terrain, Self::Features];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Terrain => "terrain",
            Self::Features => "features",
        }
    }
}

/// What a run needs.
#[derive(Clone)]
pub struct Config {
    pub java: String,
    pub jar: PathBuf,
    pub dir: PathBuf,
    pub seed: i64,
    pub set: Set,
    /// `data/vanilla/<version>/data`, for the terrain pack.
    pub vanilla_data: PathBuf,
    pub data_format: u64,
}

impl Config {
    fn start(&self) -> Result<Server> {
        if self.dir.exists() {
            std::fs::remove_dir_all(&self.dir)?;
        }
        // The pack must exist before the server creates the world.
        let mut extra = String::new();
        if self.set == Set::Terrain {
            pack::write(
                &self.dir.join("world"),
                &self.vanilla_data,
                self.data_format,
            )?;
            extra = format!("initial-enabled-packs=vanilla,file/{}\n", pack::NAME);
        }
        Server::start(&self.java, &self.jar, &self.dir, self.seed, &extra)
    }

    pub fn world(&self) -> WorldFolder {
        WorldFolder::new(self.dir.join("world"))
    }
}

/// Makes the world and returns the chunk of its spawn point.
pub fn probe_spawn(cfg: &Config) -> Result<(i32, i32)> {
    cfg.start_clean_then_stop()?;
    let level = cfg.world().read_level_dat()?;
    let pos = level
        .get("Data")
        .and_then(Nbt::as_compound)
        .and_then(|d| d.get("spawn"))
        .and_then(Nbt::as_compound)
        .and_then(|s| s.get("pos"));
    match pos {
        Some(Nbt::IntArray(p)) if p.len() == 3 => Ok((p[0].div_euclid(16), p[2].div_euclid(16))),
        _ => bail!("level.dat has no Data.spawn.pos"),
    }
}

impl Config {
    fn start_clean_then_stop(&self) -> Result<()> {
        self.start()?.stop()
    }
}

/// Starts a fresh world and forces each batch to load, one after another,
/// until every chunk in it has status `full`. Returns how long it took.
pub fn generate(cfg: &Config, batches: &[Batch]) -> Result<Duration> {
    let mut server = cfg.start()?;
    let started = Instant::now();
    let result = batches.iter().try_for_each(|b| force(cfg, &mut server, *b));
    let elapsed = started.elapsed();
    server.stop()?;
    result.map(|()| elapsed)
}

fn force(cfg: &Config, server: &mut Server, batch: Batch) -> Result<()> {
    let (min, max) = (batch.min, batch.max);
    server.command(&format!(
        "forceload add {} {} {} {}",
        min.0 * 16,
        min.1 * 16,
        max.0 * 16,
        max.1 * 16
    ))?;
    let polled = wait_for(BATCH_TIMEOUT, || {
        std::thread::sleep(Duration::from_secs(2));
        server.command("save-all flush")?;
        std::thread::sleep(Duration::from_secs(2));
        all_full(&cfg.world(), batch)
    });
    match polled {
        Ok(true) => Ok(()),
        Ok(false) => {
            bail!("the chunks {min:?} to {max:?} did not reach status full in {BATCH_TIMEOUT:?}")
        }
        Err(e) => Err(e),
    }
}

/// Polls until `full` says yes or the time is up, and then says what the last poll said. The
/// server may be writing while its files are read, so a poll that fails is tried again.
fn wait_for(timeout: Duration, mut full: impl FnMut() -> Result<bool>) -> Result<bool> {
    let started = Instant::now();
    loop {
        let polled = full();
        if matches!(polled, Ok(true)) || started.elapsed() > timeout {
            return polled;
        }
    }
}

fn all_full(world: &WorldFolder, batch: Batch) -> Result<bool> {
    let mut regions = world.dimension(OVERWORLD, false)?;
    for (x, z) in batch.chunks() {
        let status = regions
            .read_nbt(x, z)?
            .and_then(|c| c.get("status").and_then(Nbt::as_str).map(str::to_owned));
        if status.as_deref() != Some("minecraft:full") {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests;
