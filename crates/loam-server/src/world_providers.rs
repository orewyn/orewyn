//! The providers of the three world engine contracts that are linked into the server, and the
//! step that gives each world its providers, seed and settings from the config.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context as _, bail};
use loam_config::Config;
use loam_edge::RegistrySync;
use loam_kernel::{ChunkWorld, Providers, Settings};
use loam_world::provider::{Lighting, WorldCtx, WorldGenerator, WorldStorage};
use loam_world::{BiomeRegistry, BlockRegistry, Dimension, Formats, Strategy, seed_from_text};

/// Providers of the world engine contracts, by plugin ID. The server links the first-party ones;
/// a test adds its own.
#[derive(Clone, Default)]
pub struct WorldProviders {
    generators: BTreeMap<String, Arc<dyn WorldGenerator>>,
    storages: BTreeMap<String, Arc<dyn WorldStorage>>,
    lightings: BTreeMap<String, Arc<dyn Lighting>>,
}

impl WorldProviders {
    /// Adds a generator that worlds name in `generator`.
    #[must_use]
    pub fn generator(mut self, id: &str, g: Arc<dyn WorldGenerator>) -> Self {
        self.generators.insert(id.to_owned(), g);
        self
    }

    /// Adds a storage that worlds name in `storage`.
    #[must_use]
    pub fn storage(mut self, id: &str, s: Arc<dyn WorldStorage>) -> Self {
        self.storages.insert(id.to_owned(), s);
        self
    }

    /// Adds a lighting provider that worlds name in `lighting`.
    #[must_use]
    pub fn lighting(mut self, id: &str, l: Arc<dyn Lighting>) -> Self {
        self.lightings.insert(id.to_owned(), l);
        self
    }
}

/// What the config and the providers decided for the worlds.
pub(crate) struct Chunked {
    /// The worlds that load chunks.
    pub worlds: BTreeMap<String, ChunkWorld>,
    /// The spawn points that storage or the generator found, for worlds with no `spawn`.
    pub spawns: BTreeMap<String, (f64, f64, f64)>,
    /// The block states, for the edge.
    pub blocks: Option<Arc<BlockRegistry>>,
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

fn random_seed() -> i64 {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    i64::try_from(t & u128::from(u64::MAX >> 1)).unwrap_or(0)
}

fn read_blocks(data_dir: &Path) -> anyhow::Result<BlockRegistry> {
    let path = data_dir
        .join(loam_edge::VERSION_NAME)
        .join("reports/blocks.json");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}: run `cargo xtask extract-data`", path.display()))?;
    BlockRegistry::from_report(&text).with_context(|| path.display().to_string())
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
) -> anyhow::Result<Chunked> {
    let mut out = Chunked {
        worlds: BTreeMap::new(),
        spawns: BTreeMap::new(),
        blocks: None,
    };
    let loads = |w: &loam_config::WorldDef| {
        w.generator.is_some() || w.storage.is_some() || w.lighting.is_some()
    };
    if !config.worlds.worlds.iter().any(loads) {
        return Ok(out);
    }
    let mut p = p.clone();
    first_party(&mut p, config)?;
    let p = &p;
    let blocks = Arc::new(read_blocks(&config.data_dir)?);
    let names = sync
        .registries
        .iter()
        .find(|(n, _)| n == "minecraft:worldgen/biome")
        .map(|(_, e)| e.clone())
        .unwrap_or_default();
    let biomes = BiomeRegistry::new(names);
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
    for w in config.worlds.worlds.iter().filter(|w| loads(w)) {
        let (world, spawn) = one_world(&shared, p, w)?;
        if let Some(spawn) = spawn {
            out.spawns.insert(w.id.clone(), spawn);
        }
        out.worlds.insert(w.id.clone(), world);
    }
    out.blocks = Some(blocks);
    Ok(out)
}

struct Shared<'a> {
    config: &'a Config,
    blocks: &'a BlockRegistry,
    biomes: &'a BiomeRegistry,
    formats: Formats,
    tick: Duration,
}

type Spawn = Option<(f64, f64, f64)>;

fn one_world(
    sh: &Shared<'_>,
    p: &WorldProviders,
    w: &loam_config::WorldDef,
) -> anyhow::Result<(ChunkWorld, Spawn)> {
    let (config, blocks, biomes, formats, tick) =
        (sh.config, sh.blocks, sh.biomes, sh.formats, sh.tick);
    let share = u32::min(config.worlds.job_share, 100);
    let providers = Providers {
        generator: w
            .generator
            .as_deref()
            .map(|id| pick(&p.generators, &w.id, "generator", id))
            .transpose()?,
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
    };
    let meta = match &providers.storage {
        Some(s) => s
            .open(&w.id, &w.path)
            .map_err(|e| anyhow::anyhow!("world `{}` did not open: {e}", w.id))?,
        None => loam_world::codec::WorldMeta::default(),
    };
    let configured = seed_from_text(&w.seed);
    if let (Some(kept), Some(set)) = (meta.seed, configured)
        && kept != set
    {
        tracing::warn!(world = %w.id, "the config seed {set} differs from the seed {kept} that storage keeps; the stored seed wins");
    }
    let seed = meta.seed.or(configured).unwrap_or_else(random_seed);
    let mut spawn: Spawn = None;
    let ctx = WorldCtx {
        world: w.id.clone(),
        seed,
    };
    if !w.spawn_set {
        let found = meta
            .spawn
            .or_else(|| providers.generator.as_ref().and_then(|g| g.spawn(&ctx)));
        spawn = found.map(|(x, y, z)| (f64::from(x) + 0.5, f64::from(y), f64::from(z) + 0.5));
    }
    let Some(air) = blocks.state_id("minecraft:air", &[]) else {
        bail!("the block report has no `minecraft:air`");
    };
    let settings = Settings {
        dimension: Dimension::OVERWORLD,
        formats,
        air,
        biome: biomes.id("minecraft:plains").unwrap_or(0),
        view_distance: config.worlds.view_distance,
        unload_delay: u64::from(config.worlds.unload_delay),
        save_interval: u64::from(config.worlds.save_interval),
        job_budget: Some(tick * share / 100),
    };
    Ok((
        ChunkWorld {
            providers,
            seed,
            settings,
        },
        spawn,
    ))
}

/// The world set, with the spawn points that storage or a generator found.
pub(crate) fn with_spawns(mut set: loam_model::WorldSet, found: &Chunked) -> loam_model::WorldSet {
    for w in &mut set.worlds {
        if let Some(spawn) = found.spawns.get(&w.id) {
            w.spawn = *spawn;
        }
    }
    set
}

/// Adds the first-party providers that a world names and the caller did not give.
fn first_party(p: &mut WorldProviders, config: &Config) -> anyhow::Result<()> {
    const LIGHT: &str = "vanilla:lighting";
    let wants = config
        .worlds
        .worlds
        .iter()
        .any(|w| w.lighting.as_deref() == Some(LIGHT));
    if wants && !p.lightings.contains_key(LIGHT) {
        let path = config
            .data_dir
            .join(loam_edge::VERSION_NAME)
            .join("reports/light.json");
        let text = std::fs::read_to_string(&path).with_context(|| {
            format!("reading {}: run `cargo xtask extract-data`", path.display())
        })?;
        let props = loam_light::LightProps::from_report(&text)
            .map_err(|e| anyhow::anyhow!("{}: {e}", path.display()))?;
        p.lightings.insert(
            LIGHT.to_owned(),
            Arc::new(loam_light::VanillaLighting::new(Arc::new(props))),
        );
    }
    Ok(())
}
