//! One run of the vanilla server that pre-generates a set of chunks.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use anyhow::{Result, bail};
use orewyn::protocol::Nbt;
use orewyn::storage::anvil::WorldFolder;

use super::dimension::Dimension;
use super::order;
use super::pack;
use super::plan::Batch;
use super::preset::Preset;
use super::server::Server;

/// How long one batch may take to reach `full`.
const BATCH_TIMEOUT: Duration = Duration::from_mins(30);

/// The two reference sets ([parity](../../../docs/design/parity.md)).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Set {
    /// Every biome's feature list is empty; carvers stay.
    Terrain,
    /// The vanilla data, features included.
    Features,
    /// The vanilla data with `generate-structures=true`.
    Structures,
}

impl Set {
    pub const ALL: [Self; 3] = [Self::Terrain, Self::Features, Self::Structures];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Terrain => "terrain",
            Self::Features => "features",
            Self::Structures => "structures",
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
    pub dimension: Dimension,
    /// `data/vanilla/<version>/data`, for the terrain pack.
    pub vanilla_data: PathBuf,
    pub data_format: u64,
    /// The jar of the agent that records the decoration order.
    pub agent: PathBuf,
    /// The world preset of `--preset`; `None` records the normal world.
    pub preset: Option<&'static Preset>,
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
        if self.set == Set::Structures {
            // A later line of a properties file wins over the recorder's `false`.
            extra.push_str("generate-structures=true\n");
        }
        if let Some(preset) = self.preset {
            extra.push_str(preset.properties);
        }
        let mut command = std::process::Command::new(&self.java);
        let mut agent = std::ffi::OsString::from("-javaagent:");
        agent.push(&self.agent);
        agent.push("=");
        agent.push(self.order_file());
        command.arg(agent).arg("-jar").arg(&self.jar).arg("nogui");
        Server::launch(command, &self.dir, self.seed, &extra)
    }

    /// Where the agent writes the decoration order of this run.
    pub fn order_file(&self) -> PathBuf {
        self.dir.join(order::ORDER_FILE)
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
    // Ticks change blocks after generation, and the reference is what generation decided.
    server.command("tick freeze")?;
    let started = Instant::now();
    let result = batches.iter().try_for_each(|b| force(cfg, &mut server, *b));
    let elapsed = started.elapsed();
    server.stop()?;
    result.map(|()| elapsed)
}

fn force(cfg: &Config, server: &mut Server, batch: Batch) -> Result<()> {
    let (min, max) = (batch.min, batch.max);
    server.command(&cfg.dimension.forceload(min, max))?;
    let started = Instant::now();
    loop {
        std::thread::sleep(Duration::from_secs(2));
        server.command("save-all flush")?;
        std::thread::sleep(Duration::from_secs(2));
        if all_full(cfg, batch)? {
            return Ok(());
        }
        if started.elapsed() > BATCH_TIMEOUT {
            bail!("the chunks {min:?} to {max:?} did not reach status full in {BATCH_TIMEOUT:?}");
        }
    }
}

fn all_full(cfg: &Config, batch: Batch) -> Result<bool> {
    let mut regions = cfg.world().dimension(cfg.dimension.id, false)?;
    for (x, z) in batch.chunks() {
        // The server may still be writing the region file: a chunk that does not read is not
        // ready yet, and `BATCH_TIMEOUT` ends a chunk that never reads.
        let Ok(chunk) = regions.read_nbt(x, z) else {
            return Ok(false);
        };
        let status = chunk.and_then(|c| c.get("status").and_then(Nbt::as_str).map(str::to_owned));
        if status.as_deref() != Some("minecraft:full") {
            return Ok(false);
        }
    }
    Ok(true)
}
