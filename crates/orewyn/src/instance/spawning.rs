//! `vanilla:spawning`, for the worlds that move by `vanilla:physics`.

use std::sync::Arc;

use anyhow::Context as _;
use orewyn_shared::world::spawning::Spawning;
use orewyn_shared::world::{BiomeRegistry, BlockRegistry};

use crate::config::Config;
use crate::instance::WorldProviders;
use crate::instance::first_party::PHYSICS;
use crate::kernel::ChunkWorld;
use crate::plugin::{Part, Parts};

/// The spawn cycle of the worlds that move by `vanilla:physics`; `None` when no world does.
fn load(
    p: &WorldProviders,
    config: &Config,
    blocks: &Arc<BlockRegistry>,
    biomes: &BiomeRegistry,
) -> anyhow::Result<Option<Arc<dyn Spawning>>> {
    let named = |w: &crate::config::WorldDef| w.physics.as_deref() == Some(PHYSICS);
    let (true, Some(physics)) = (
        config.worlds.worlds.iter().any(named),
        p.physics.get(PHYSICS),
    ) else {
        return Ok(None);
    };
    let dir = config.data_dir.join(crate::version::VERSION_NAME);
    let spawning = crate::vanilla::spawning::VanillaSpawning::load(
        &dir,
        Arc::clone(blocks),
        biomes,
        Arc::clone(physics),
    )
    .context("run `cargo xtask extract-data`")?;
    let natural = Parts::of(&config.plugins.toggles)?.on(Part::Mobs);
    let spawning = if natural {
        spawning
    } else {
        spawning.only_rules()
    };
    Ok(Some(Arc::new(spawning)))
}

/// Gives the worlds that move by `vanilla:physics` the spawn cycle.
pub(crate) fn add<'a>(
    worlds: impl Iterator<Item = (&'a String, &'a mut ChunkWorld)>,
    p: &WorldProviders,
    config: &Config,
    blocks: &Arc<BlockRegistry>,
    biomes: &BiomeRegistry,
) -> anyhow::Result<()> {
    let Some(spawning) = load(p, config, blocks, biomes)? else {
        return Ok(());
    };
    let moves_by_vanilla = |id: &str| {
        let worlds = &config.worlds.worlds;
        worlds
            .iter()
            .any(|w| w.id == id && w.physics.as_deref() == Some(PHYSICS))
    };
    for (id, world) in worlds {
        if moves_by_vanilla(id) {
            world.providers.spawning = Some(Arc::clone(&spawning));
        }
    }
    Ok(())
}
