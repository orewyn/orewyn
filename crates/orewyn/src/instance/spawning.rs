//! `vanilla:spawning`, for the worlds that move by `vanilla:physics`.

use std::collections::BTreeMap;
use std::sync::Arc;

use anyhow::Context as _;
use orewyn_shared::world::physics::Physics;
use orewyn_shared::world::{BiomeRegistry, BlockRegistry};

use crate::config::Config;
use crate::instance::WorldProviders;
use crate::instance::first_party::PHYSICS;
use crate::instance::tagged::{Cycle, Tagged};
use crate::kernel::ChunkWorld;
use crate::plugin::{Part, Parts};
use crate::vanilla::spawning::VanillaSpawning;

/// The spawn cycle of the worlds that move by `vanilla:physics`; `None` when no world does.
fn load(
    p: &WorldProviders,
    config: &Config,
    blocks: &Arc<BlockRegistry>,
    biomes: &BiomeRegistry,
    tags: &orewyn_datapack::Tags,
) -> anyhow::Result<Option<Arc<VanillaSpawning>>> {
    let named = |w: &crate::config::WorldDef| w.physics.as_deref() == Some(PHYSICS);
    let (true, Some(physics)) = (
        config.worlds.worlds.iter().any(named),
        p.physics.get(PHYSICS),
    ) else {
        return Ok(None);
    };
    let spawning = read(config, blocks, biomes, tags, Arc::clone(physics))?;
    Ok(Some(Arc::new(spawning)))
}

/// `vanilla:spawning` with the tags of `tags`.
pub(super) fn read(
    config: &Config,
    blocks: &Arc<BlockRegistry>,
    biomes: &BiomeRegistry,
    tags: &orewyn_datapack::Tags,
    physics: Arc<dyn Physics>,
) -> anyhow::Result<VanillaSpawning> {
    let dir = config.data_dir.join(crate::version::VERSION_NAME);
    let blocks = Arc::clone(blocks);
    let spawning = VanillaSpawning::load(&dir, tags, blocks, biomes, physics)
        .context("run `cargo xtask extract-data`")?;
    let natural = Parts::of(&config.plugins.toggles)?.on(Part::Mobs);
    Ok(if natural {
        spawning
    } else {
        spawning.only_rules()
    })
}

/// Gives the worlds that move by `vanilla:physics` the spawn cycle. A world whose mobs are a
/// plugin's spawns by the lists of that plugin.
pub(crate) fn add<'a>(
    worlds: impl Iterator<Item = (&'a String, &'a mut ChunkWorld)>,
    p: &WorldProviders,
    config: &Config,
    blocks: &Arc<BlockRegistry>,
    biomes: &BiomeRegistry,
    tags: &orewyn_datapack::Tags,
    tagged: &mut Tagged,
) -> anyhow::Result<()> {
    let Some(spawning) = load(p, config, blocks, biomes, tags)? else {
        return Ok(());
    };
    let moves_by_vanilla = |id: &str| {
        let worlds = &config.worlds.worlds;
        worlds
            .iter()
            .any(|w| w.id == id && w.physics.as_deref() == Some(PHYSICS))
    };
    let mut listed: BTreeMap<String, Cycle> = BTreeMap::new();
    for (id, world) in worlds {
        if !moves_by_vanilla(id) {
            continue;
        }
        let mobs = world.providers.mobs.as_ref();
        let plugin = mobs.and_then(|m| Some((m.plugin()?.to_owned(), Arc::clone(m))));
        let cycle = match plugin {
            Some((plugin, mobs)) => listed
                .entry(plugin)
                .or_insert_with(|| Cycle {
                    spawning: Arc::new(spawning.listed_by(Arc::clone(&mobs))),
                    mobs: Some(mobs),
                })
                .clone(),
            None => Cycle {
                mobs: None,
                spawning: Arc::<VanillaSpawning>::clone(&spawning),
            },
        };
        let known = |c: &Cycle| Arc::ptr_eq(&c.spawning, &cycle.spawning);
        if !tagged.spawning.iter().any(known) {
            tagged.spawning.push(cycle.clone());
        }
        world.providers.spawning = Some(cycle.spawning);
    }
    Ok(())
}
