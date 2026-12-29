//! `orewyn upgrade`: every chunk of a world, ahead of time, on the pool.

use crate::config::Config;
use crate::kernel::Pool;
use anyhow::{Context as _, bail};

use crate::instance::{first_party, vanilla};

/// What a full upgrade did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Upgraded {
    /// Chunks that the world holds.
    pub chunks: usize,
    /// Chunks that were older.
    pub upgraded: usize,
}

/// Upgrades the world `id` of the config: its layout, `level.dat` and every chunk of every
/// dimension. A second run finds nothing older and changes nothing.
///
/// # Errors
///
/// Fails if the config has no such world, the world is read-only or does not use
/// `vanilla:anvil` or `linear:storage`, or a file or chunk cannot be upgraded.
pub fn upgrade_world(config: &Config, id: &str) -> anyhow::Result<Upgraded> {
    let world = config
        .worlds
        .worlds
        .iter()
        .find(|w| w.id == id)
        .with_context(|| format!("the config has no world `{id}`"))?;
    let Some(format) = world
        .storage
        .as_deref()
        .and_then(first_party::folder_format)
    else {
        bail!("world `{id}` uses neither `vanilla:anvil` nor `linear:storage`");
    };
    if world.read_only {
        bail!("world `{id}` is `read-only`: an upgrade would write it");
    }
    let report = vanilla::read_blocks(&config.data_dir)?;
    let sync = vanilla::load(&config.data_dir, &report)?;
    let (blocks, biomes) = vanilla::registries(&config.data_dir, &report, &sync)?;
    let storage = first_party::anvil_storage(
        &config.data_dir,
        &blocks,
        &biomes,
        config.worlds.keep_upgrade_backup,
        &config.worlds.allowed_links,
    )?
    .with_region_format(format);
    // The lock is held until the last region file is written.
    let (jobs, _lock) = storage.upgrade_jobs(&world.path)?;
    let workers = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let pool = Pool::new(workers).context("starting the pool")?;
    let total = jobs.len();
    let mut done = Upgraded::default();
    let mut jobs = jobs.into_iter().peekable();
    let mut files = 0;
    while jobs.peek().is_some() {
        let mut batch: Vec<_> = jobs.by_ref().take(workers).collect();
        for report in pool.map(&mut batch, |job| job.run()) {
            let report = report?;
            done.chunks += report.chunks;
            done.upgraded += report.upgraded;
        }
        files += batch.len();
        tracing::info!(
            minecraft.operation.done = files,
            minecraft.operation.total = total,
            minecraft.world.chunk.count = done.upgraded,
            "upgrading region files"
        );
    }
    storage.upgrade_done(&world.path)?;
    Ok(done)
}
