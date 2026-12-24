//! `TerrainGenerator`: the `noise` status of a dimension, from a seed to the blocks of a
//! chunk: climate and biomes, carving mask, aquifer, ore veins, surface rules and stone.

use crate::vanilla::worldgen::math::java;
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use orewyn_shared::world::Preset;
use serde_json::Value;

mod env;
mod preset;

use super::aquifer::Config;
use super::load_carvers::load_carvers;
use super::material::{Loader, MaterialContext, MaterialRule, OreVeinRule};
use super::router::Router;
use super::surface::SurfaceExtensions;
use super::{Bound, ChunkBuffer, NoiseChunk, NoiseSettings, fill_chunk};
use crate::vanilla::worldgen::biome::{BiomeContext, BiomeProvider, ChunkBiomes};
use crate::vanilla::worldgen::carver::{Carver, ChunkPos, generate_carving_mask};
use crate::vanilla::worldgen::data::{DataError, WorldgenData};
use crate::vanilla::worldgen::density::Sampler;
use crate::vanilla::worldgen::random::WorldFactory;
use crate::vanilla::worldgen::state::{Anchors, RandomState};
use crate::vanilla::worldgen::stem::Stem;
use crate::vanilla::worldgen::structure::Beardifier;
use crate::vanilla::worldgen::volume::Volume;

/// Reads the dimension's material rule; `ore_vein` comes through the loader's hook.
fn load_material_rule(
    data: &WorldgenData,
    state: &RandomState,
    json: &Value,
) -> Result<Box<dyn MaterialRule>, DataError> {
    let hook = |ty: &str, json: &Value| -> Result<Option<Box<dyn MaterialRule>>, DataError> {
        if ty != "ore_vein" {
            return Ok(None);
        }
        Ok(Some(Box::new(OreVeinRule::from_json(state, json)?)))
    };
    Loader::new(data, state, &hook).rule(json)
}

/// The terrain of one dimension and seed.
pub struct TerrainGenerator {
    pub(super) seed: i64,
    /// The surface rule tree with its ore veins, read once for every chunk.
    rule: Box<dyn MaterialRule>,
    pub(super) state: Arc<RandomState>,
    pub(super) stem: Stem,
    pub(super) settings: NoiseSettings,
    pub(super) final_density: Sampler,
    pub(super) aquifer_config: Option<Config>,
    chunk_surface_level: Sampler,
    extensions: SurfaceExtensions,
    carvers: BTreeMap<String, Carver>,
    biome_carvers: BTreeMap<String, Vec<String>>,
    pub(super) biomes: Box<dyn BiomeProvider>,
    /// The noise biome grids of the chunks asked for last, shared by neighbours.
    pub(super) grids: super::biomes::GridCache,
    /// The biomes of carver sources, which neighbours ask again.
    pub(super) source_biomes: super::biomes::SourceBiomes,
    /// The layers of a flat world, which has no noise terrain.
    pub(super) layers: Option<super::flat::Layers>,
}

impl TerrainGenerator {
    /// `getOrCreateRandomFactory(name)` of the world's random state.
    #[must_use]
    pub fn random_factory(&self, name: &str) -> WorldFactory {
        self.state.random_factory(name)
    }

    /// The overworld generator for `seed` over the extracted data in `vanilla_dir`.
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub fn new(vanilla_dir: &Path, seed: i64) -> Result<Self, DataError> {
        Self::for_stem(vanilla_dir, Stem::OVERWORLD, seed)
    }

    /// The generator of `stem` for `seed`.
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub fn for_stem(vanilla_dir: &Path, stem: Stem, seed: i64) -> Result<Self, DataError> {
        Self::for_preset(vanilla_dir, stem, seed, &Preset::Normal)
    }

    /// The generator of `stem` under a world preset, which only the overworld has.
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub fn for_preset(
        vanilla_dir: &Path,
        stem: Stem,
        seed: i64,
        preset: &Preset,
    ) -> Result<Self, DataError> {
        let data = WorldgenData::new(vanilla_dir);
        let noise = preset::noise_settings(&stem, preset);
        let settings = NoiseSettings::parse(&*data.read("noise_settings", noise)?)?;
        let layers = match preset {
            Preset::Flat(flat) => Some(super::flat::Layers::new(flat)),
            _ => None,
        };
        let anchors = match layers {
            Some(_) => super::flat::Layers::anchors(stem.dimension),
            None => settings.anchors(stem.dimension),
        };
        let state = Arc::new(RandomState::with_algorithm(
            data.clone(),
            seed,
            anchors,
            settings.algorithm,
        ));
        let router = Router::compile(&state, &settings.router)?;
        let context = BiomeContext {
            state: &state,
            climate: router.climate,
            vanilla_dir,
        };
        let biomes = preset::biomes(&stem, preset, &context)?;
        let carved = if layers.is_some() {
            &[]
        } else {
            biomes.possible()
        };
        let (carvers, biome_carvers) = load_carvers(&data, carved)?;
        let aquifer_config = settings
            .aquifers
            .as_ref()
            .map(|json| Config::from_json(&state, json))
            .transpose()?;
        let rule = load_material_rule(&data, &state, &settings.material_rule)?;
        Ok(Self {
            rule,
            aquifer_config,
            extensions: SurfaceExtensions::new(&state, settings.sea_level)?,
            final_density: router.final_density,
            chunk_surface_level: router.chunk_surface_level,
            seed,
            state,
            stem,
            settings,
            carvers,
            biome_carvers,
            biomes,
            grids: super::biomes::GridCache::default(),
            source_biomes: super::biomes::SourceBiomes::default(),
            layers,
        })
    }

    /// The dimension that the generator fills.
    #[must_use]
    pub fn stem(&self) -> &Stem {
        &self.stem
    }

    /// The heights that the noise fills and that vertical anchors resolve against.
    #[must_use]
    pub fn anchors(&self) -> Anchors {
        self.state.anchors()
    }

    /// `possibleBiomes()` of the dimension's biome source.
    #[must_use]
    pub fn possible_biomes(&self) -> &[String] {
        self.biomes.possible()
    }

    /// The biome at a quart position.
    #[must_use]
    pub fn biome_at_quart(&self, qx: i32, qy: i32, qz: i32) -> Arc<str> {
        self.biomes.biome(qx, qy, qz)
    }

    /// The `noise` status of chunk `(cx, cz)`: stone, ore veins, fluids and the surface,
    /// with the carvers' blocks removed.
    ///
    /// # Errors
    /// When the data of a rule or a biome is missing or malformed.
    pub fn generate(&self, cx: i32, cz: i32) -> Result<ChunkBuffer, DataError> {
        self.generate_with_biomes(cx, cz).map(|(blocks, _)| blocks)
    }

    /// Like [`Self::generate`], with the block biomes that the surface rules read, which are
    /// the biomes that the chunk keeps.
    ///
    /// # Errors
    /// When the data of a rule or a biome is missing or malformed.
    pub fn generate_with_biomes(
        &self,
        cx: i32,
        cz: i32,
    ) -> Result<(ChunkBuffer, Arc<ChunkBiomes>), DataError> {
        self.generate_bearded(cx, cz, None)
    }

    /// Like [`Self::generate_with_biomes`], with the terrain shaped around structures.
    ///
    /// # Errors
    /// When the data of a rule or a biome is missing or malformed.
    pub fn generate_bearded(
        &self,
        cx: i32,
        cz: i32,
        beard: Option<&Beardifier>,
    ) -> Result<(ChunkBuffer, Arc<ChunkBiomes>), DataError> {
        if let Some(layers) = &self.layers {
            let biomes = Arc::new(self.chunk_biomes(cx, cz));
            return Ok((layers.chunk(self.stem.dimension), biomes));
        }
        let anchors = self.anchors();
        let volume = Volume::new(
            [16, java::index(anchors.height), 16],
            [cx * 16, anchors.min_y, cz * 16],
        );
        let aquifer = self.aquifer(&volume);
        let mut noise = NoiseChunk::with_beard(volume, &self.final_density, aquifer, beard);
        let carving = generate_carving_mask(
            self.seed,
            ChunkPos { x: cx, z: cz },
            anchors,
            (anchors.min_y, anchors.min_y + anchors.height - 1),
            7,
            |source| self.carvers_of(source),
        );
        let (env, biomes) = self.env(cx, cz)?;
        let mut ctx = MaterialContext::with_env(Arc::clone(&env));
        let surface = Volume::new([16, 1, 16], [cx * 16, 0, cz * 16]);
        let levels = Bound::sample_volume(&self.chunk_surface_level, &surface);
        ctx.set_preliminary_surface(levels, surface);
        ctx.set_chunk(volume);
        let mut evaluator = self.rule.compile(&mut ctx);
        let mut chunk = ChunkBuffer::new(anchors.min_y, java::index(anchors.height));
        fill_chunk(
            &mut chunk,
            &mut noise,
            carving.as_ref(),
            &mut ctx,
            evaluator.as_mut(),
            &self.extensions,
            &env,
        )?;
        Ok((chunk, biomes))
    }
}
