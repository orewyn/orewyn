//! The providers of the three world engine contracts that are linked into the server, and the
//! step that gives each world its providers, seed and settings from the config.

mod set;

pub use set::WorldProviders;

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use crate::config::Config;
use crate::edge::RegistrySync;
use crate::instance::seed::world_seed;
use crate::instance::vanilla::read_dimension_type;
use crate::kernel::{ChunkWorld, Providers, TemplateWorlds};
use crate::plugin::host::WasmGenerator;
use anyhow::Context as _;
use orewyn_shared::world::Preset;
use orewyn_shared::world::physics::Physics;
use orewyn_shared::world::provider::{WorldCtx, WorldGenerator, check_dimension};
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
}

fn pick<T: ?Sized>(
    map: &BTreeMap<String, Arc<T>>,
    world: &str,
    key: &str,
    id: &str,
) -> anyhow::Result<Arc<T>> {
    map.get(id).cloned().with_context(|| {
        format!("world `{world}` has `{key} = \"{id}\"`, but no plugin with that ID provides it")
    })
}

/// The generator that a world names: one linked into the server, or else a plugin, which the host
/// finds when it loads the plugins and refuses to start without.
fn generator(
    p: &WorldProviders,
    wasm: &mut BTreeMap<String, Arc<WasmGenerator>>,
    id: &str,
) -> Arc<dyn WorldGenerator> {
    if let Some(g) = p.generators.get(id) {
        return Arc::clone(g);
    }
    let g = wasm
        .entry(id.to_owned())
        .or_insert_with(|| WasmGenerator::new(id));
    let generator: Arc<dyn WorldGenerator> = Arc::<WasmGenerator>::clone(g);
    generator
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
    tick: Duration,
    replay: Option<&BTreeMap<String, i64>>,
) -> anyhow::Result<Chunked> {
    let loads = |w: &crate::config::WorldDef| {
        w.generator.is_some() || w.storage.is_some() || w.lighting.is_some() || w.physics.is_some()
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
    };
    let mut p = p.clone();
    crate::instance::first_party::add(&mut p, config, &blocks, &biomes)?;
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
        tick,
    };
    // Overworlds open first, so that a save that they share with another dimension gets its
    // seed and spawn point from them.
    let mut order: Vec<_> = config.worlds.worlds.iter().filter(|w| loads(w)).collect();
    order.sort_by_key(|w| w.dimension != DimensionType::OVERWORLD);
    for w in order {
        let (world, spawn) = one_world(&shared, p, w, &mut out.generators, replay)?;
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
    // Temporary worlds can also name a generator plugin that a configured world names.
    let mut p = p.clone();
    for (id, g) in &out.generators {
        let g: Arc<WasmGenerator> = Arc::clone(g);
        p.generators.insert(id.clone(), g);
    }
    out.templates = crate::instance::templates::open(&shared, &p)?;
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
    pub(crate) tick: Duration,
}

type Spawn = Option<(f64, f64, f64)>;

/// The overworld preset of a world: the one that its storage keeps, else the config's. A
/// stored `normal` leaves the config's, since orewyn writes it for every new world. So does a
/// stored preset that names what only a data pack has.
fn preset_of(providers: &Providers, w: &crate::config::WorldDef) -> anyhow::Result<Preset> {
    let stored = match &providers.storage {
        Some(storage) => storage
            .preset(&w.id)
            .map_err(|e| anyhow::anyhow!("world `{}`: {e}", w.id))?,
        None => None,
    };
    let Some(stored) = stored.filter(|p| *p != Preset::Normal) else {
        return Ok(w.preset.clone());
    };
    if let Some(generator) = &providers.generator {
        let ctx = WorldCtx {
            world: w.id.clone(),
            seed: 0,
            structures: w.structures,
            preset: stored.clone(),
        };
        if let Err(e) = generator.dimension_types(&ctx) {
            tracing::warn!(world = %w.id, "the preset of the stored world is left out: {e}");
            return Ok(w.preset.clone());
        }
    }
    if w.preset != Preset::Normal && w.preset != stored {
        tracing::warn!(world = %w.id, "the stored world has another preset, which wins over `preset`");
    }
    Ok(stored)
}

fn one_world(
    sh: &Shared<'_>,
    p: &WorldProviders,
    w: &crate::config::WorldDef,
    wasm: &mut BTreeMap<String, Arc<WasmGenerator>>,
    replay: Option<&BTreeMap<String, i64>>,
) -> anyhow::Result<(ChunkWorld, Spawn)> {
    let config = sh.config;
    let providers = Providers {
        generator: w.generator.as_deref().map(|id| generator(p, wasm, id)),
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
        // The named physics, and vanilla's for a world that trusts its clients: blocks fall
        // there too.
        physics: match w.physics.as_deref() {
            Some(id) => Some(pick(&p.physics, &w.id, "physics", id)?),
            None => p
                .physics
                .get(crate::instance::first_party::PHYSICS)
                .cloned(),
        },
    };
    // A replay reads the worlds and writes nothing to them.
    let mut providers = providers;
    if replay.is_some() {
        providers.storage = providers
            .storage
            .map(crate::instance::replay::detached::worlds);
    }
    let dimension = read_dimension_type(&config.data_dir, &w.dimension)?;
    let meta = match &providers.storage {
        Some(s) if w.read_only => s.open_read_only(&w.id, &w.path, &dimension),
        Some(s) => s.open(&w.id, &w.path, &dimension),
        None => Ok(orewyn_shared::world::codec::WorldMeta::default()),
    }
    .map_err(|e| anyhow::anyhow!("world `{}` did not open: {e}", w.id))?;
    let recorded = replay.and_then(|seeds| seeds.get(&w.id).copied());
    let seed = recorded.unwrap_or_else(|| world_seed(&w.id, &w.seed, meta.seed));
    let mut spawn: Spawn = None;
    let ctx = WorldCtx {
        world: w.id.clone(),
        seed,
        structures: w.structures,
        preset: preset_of(&providers, w)?,
    };
    // A plugin generator is checked by the host, once the plugins have loaded.
    if let (Some(id), Some(g)) = (&w.generator, &providers.generator) {
        match wasm.get(id) {
            Some(plugin) => plugin.serves(&ctx, &dimension.id),
            None => check_dimension(g.as_ref(), id, &ctx, &dimension.id)
                .map_err(|e| anyhow::anyhow!(e))?,
        }
    }
    let mut found_spawn = None;
    if !w.spawn_set {
        let found = meta
            .spawn
            .or_else(|| providers.generator.as_ref().and_then(|g| g.spawn(&ctx)));
        found_spawn = found;
        spawn = found.map(|(x, y, z)| (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5));
    }
    if let Some(s) = providers.storage.as_ref().filter(|_| !w.read_only) {
        s.world_ready(&w.id, seed, found_spawn, &ctx.preset)
            .map_err(|e| anyhow::anyhow!("world `{}` could not keep its seed: {e}", w.id))?;
    }
    let mut settings = crate::instance::templates::settings(sh, &dimension)?;
    settings.read_only = w.read_only;
    Ok((
        ChunkWorld {
            portals: crate::instance::portal_links::of(w, &config.worlds.worlds),
            providers,
            seed,
            structures: w.structures,
            preset: ctx.preset,
            settings,
        },
        spawn,
    ))
}
