//! The providers of the world generator, storage and lighting that are linked into the server, and the
//! step that gives each world its providers, seed and settings from the config.

mod kept;
mod pick;
mod set;

use pick::{generator, pick};

pub use set::WorldProviders;

use std::collections::BTreeMap;
use std::sync::Arc;

use crate::config::Config;
use crate::instance::{seed::world_seed, spawning, vanilla::read_dimension_type};
use crate::kernel::{ChunkWorld, Providers, TemplateWorlds};
use crate::model::RegistrySync;
use crate::plugin::host::{WasmGenerator, WasmMobs};
use orewyn_shared::world::physics::Physics;
use orewyn_shared::world::preset::Preset;
use orewyn_shared::world::provider::{WorldCtx, check_dimension};
use orewyn_shared::world::{BiomeRegistry, BlockRegistry, DimensionType, Formats, Strategy};

/// What the config and the providers decided for the worlds.
pub(crate) struct Chunked {
    /// The worlds that load chunks.
    pub worlds: BTreeMap<String, ChunkWorld>,
    /// The spawn points that storage or the generator found, for worlds with no `spawn`.
    pub spawns: BTreeMap<String, (f64, f64, f64)>,
    /// The seed of each world that loads chunks.
    pub seeds: BTreeMap<String, i64>,
    /// The physics of each world that names one.
    pub physics: BTreeMap<String, Arc<dyn Physics>>,
    /// The block states, for the edge.
    pub blocks: Arc<BlockRegistry>,
    /// What temporary worlds are made from.
    pub templates: TemplateWorlds,
    /// The generators that are plugins, by plugin ID; the host binds them when it loads the plugins.
    pub generators: BTreeMap<String, Arc<WasmGenerator>>,
    /// The mobs that are plugins, each with one world that names it.
    pub mobs: Vec<(Arc<WasmMobs>, String)>,
}

/// Gives each world that names a provider its providers, seed and settings.
///
/// # Errors
///
/// A world names a provider that does not exist, or storage cannot open a world.
pub(crate) fn chunked(
    config: &Config,
    sync: &RegistrySync,
    p: &WorldProviders,
    replay: Option<&BTreeMap<String, i64>>,
    tags: &orewyn_datapack::Tags,
) -> anyhow::Result<Chunked> {
    let loads = |w: &crate::config::WorldDef| {
        let keys = [&w.generator, &w.storage, &w.lighting, &w.physics, &w.mobs];
        keys.iter().any(|key| key.is_some())
    };
    // Every instance reads the registries, also one with void worlds only: a plugin can name
    // block states and build in a temporary world there.
    // ponytail: an instance where no plugin ever builds pays about 75 MB for it. Upgrade path:
    // read them when the first plugin that may use blocks loads, also at a reload.
    let (blocks, biomes) = crate::instance::vanilla::registries(&config.data_dir, sync)?;
    let mut out = Chunked {
        worlds: BTreeMap::new(),
        spawns: BTreeMap::new(),
        seeds: BTreeMap::new(),
        blocks: Arc::clone(&blocks),
        physics: BTreeMap::new(),
        templates: TemplateWorlds::default(),
        generators: BTreeMap::new(),
        mobs: Vec::new(),
    };
    let mut p = p.clone();
    crate::instance::first_party::add(&mut p, config, &blocks, &biomes, tags)?;
    let p = &p;
    let formats = Formats {
        blocks: Strategy::Blocks {
            global_bits: blocks.global_bits(),
        },
        biomes: Strategy::Biomes {
            global_bits: biomes.global_bits(),
        },
    };
    let shared = Shared {
        config,
        blocks: &blocks,
        biomes: &biomes,
        formats,
    };
    // Overworlds open first, so that a save that they share with another dimension gets its
    // seed and spawn point from them.
    let mut order: Vec<_> = config.worlds.worlds.iter().filter(|w| loads(w)).collect();
    order.sort_by_key(|w| w.dimension != DimensionType::OVERWORLD);
    for w in order {
        kept::check_named(w, p)?;
        let (world, spawn) = one_world(&shared, p, w, &mut out.generators, replay)?;
        kept::check_links(config, w)?;
        if let Some(spawn) = spawn {
            out.spawns.insert(w.id.clone(), spawn);
        }
        out.seeds.insert(w.id.clone(), world.seed);
        if let Some(id) = &w.physics {
            let physics = pick(&p.physics, &w.id, "physics", id)?;
            out.physics.insert(w.id.clone(), physics);
        }
        out.worlds.insert(w.id.clone(), world);
    }
    out.mobs = crate::instance::mobs::add(out.worlds.iter_mut(), config)?;
    spawning::add(out.worlds.iter_mut(), p, config, &blocks, &biomes, tags)?;
    // Temporary worlds can also name a generator plugin that a configured world names.
    let mut p = p.clone();
    for (id, g) in &out.generators {
        let g: Arc<WasmGenerator> = Arc::clone(g);
        p.generators.insert(id.clone(), g);
    }
    out.templates = crate::instance::templates::open(&shared, &p, replay.is_some())?;
    Ok(out)
}

/// The biomes, in the order of the registry that clients get.
pub(crate) fn biome_registry(sync: &RegistrySync) -> BiomeRegistry {
    let names = sync
        .registries
        .iter()
        .find(|(n, _)| n == "minecraft:worldgen/biome")
        .map(|(_, e)| e.clone())
        .unwrap_or_default();
    BiomeRegistry::new(names)
}

pub(crate) struct Shared<'a> {
    pub(crate) config: &'a Config,
    pub(crate) blocks: &'a Arc<BlockRegistry>,
    pub(crate) biomes: &'a BiomeRegistry,
    pub(crate) formats: Formats,
}

type Spawn = Option<(f64, f64, f64)>;

fn one_world(
    sh: &Shared<'_>,
    p: &WorldProviders,
    w: &crate::config::WorldDef,
    wasm: &mut BTreeMap<String, Arc<WasmGenerator>>,
    replay: Option<&BTreeMap<String, i64>>,
) -> anyhow::Result<(ChunkWorld, Spawn)> {
    let config = sh.config;
    let mut providers = Providers {
        storage: w
            .storage
            .as_deref()
            .map(|id| pick(&p.storages, &w.id, "storage", id))
            .transpose()?,
        lighting: w
            .lighting
            .as_deref()
            .map(|id| pick(&p.lightings, &w.id, "lighting", id))
            .transpose()?,
        blocks: p.blocks.clone(),
        // The named physics, or vanilla's for a world that trusts its clients.
        physics: match w.physics.as_deref() {
            Some(id) => Some(pick(&p.physics, &w.id, "physics", id)?),
            None => p
                .physics
                .get(crate::instance::first_party::PHYSICS)
                .cloned(),
        },
        ..Providers::default()
    };
    // A replay reads the worlds and writes nothing to them.
    if replay.is_some() {
        providers.storage = providers
            .storage
            .map(crate::instance::replay::detached::worlds);
    }
    let dimension = read_dimension_type(&config.data_dir, &w.dimension)?;
    let meta = match &providers.storage {
        Some(s) if w.read_only => s.open_read_only(&w.id, &w.path, &dimension),
        Some(s) => s.open(&w.id, &w.path, &dimension),
        None => Ok(crate::model::world_storage::WorldMeta::default()),
    }
    .map_err(|e| anyhow::anyhow!("world `{}` did not open: {e}", w.id))?;
    kept::check_stored(config, w, &providers, &meta)?;
    providers.generator = w.generator.as_deref().map(|id| generator(p, wasm, id));
    let recorded = replay.and_then(|seeds| seeds.get(&w.id).copied());
    let seed = recorded.unwrap_or_else(|| world_seed(&w.id, &w.seed, meta.seed));
    let ctx = WorldCtx {
        world: w.id.clone(),
        seed,
        structures: w.structures,
        dimension: dimension.id.clone(),
        preset: crate::instance::world_preset::preset_of(&providers, w)?,
    };
    // A plugin generator is checked by the host, once the plugins have loaded.
    if let (Some(id), Some(g)) = (&w.generator, &providers.generator) {
        match wasm.get(id) {
            Some(plugin) => {
                plugin.serves(&ctx, &dimension.id, !w.spawn_set && meta.spawn.is_none());
            }
            None => check_dimension(g.as_ref(), id, &ctx, &dimension.id)
                .map_err(|e| anyhow::anyhow!(e))?,
        }
    }
    let (mut found_spawn, mut spawn) = (None, None);
    if !w.spawn_set {
        found_spawn = meta
            .spawn
            .or_else(|| providers.generator.as_ref().and_then(|g| g.spawn(&ctx)));
        spawn = found_spawn.map(|(x, y, z)| (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5));
    }
    // A plugin generator that gives the spawn point is asked once the plugins have loaded,
    // and the storage keeps the seed and the spawn point together then.
    let spawn_later = !w.spawn_set
        && meta.spawn.is_none()
        && w.generator.as_ref().is_some_and(|id| wasm.contains_key(id));
    if !spawn_later {
        keep(&providers, w, seed, found_spawn, &ctx.preset)?;
    }
    let mut settings = crate::instance::templates::settings(sh, &dimension)?;
    settings.read_only = w.read_only;
    Ok((
        ChunkWorld {
            portals: crate::instance::portal_links::of(w, config),
            providers,
            seed,
            structures: w.structures,
            preset: ctx.preset,
            settings,
        },
        spawn,
    ))
}

/// Has the storage of a world that it may write keep the seed and the spawn point.
fn keep(
    providers: &Providers,
    w: &crate::config::WorldDef,
    seed: i64,
    spawn: Option<(i32, i32, i32)>,
    preset: &Preset,
) -> anyhow::Result<()> {
    if let Some(s) = providers.storage.as_ref().filter(|_| !w.read_only) {
        s.world_ready(&w.id, seed, spawn, preset)
            .map_err(|e| anyhow::anyhow!("world `{}` could not keep its seed: {e}", w.id))?;
    }
    Ok(())
}
