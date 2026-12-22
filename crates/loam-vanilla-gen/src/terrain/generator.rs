//! `TerrainGenerator`: the `noise` status of a dimension, from a seed to the blocks of a
//! chunk: climate and biomes, carving mask, aquifer, ore veins, surface rules and stone.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;

use super::aquifer::{Aquifer, Config, NoiseBasedAquifer, SeaFluidPicker};
use super::load_carvers::load_carvers;
use super::material::{Loader, MaterialContext, MaterialRule, OreVeinRule, SurfaceEnv};
use super::router::Router;
use super::surface::{MaterialSystem, SurfaceExtensions};
use super::{Bound, ChunkBuffer, NoiseChunk, NoiseSettings, fill_chunk};
use crate::biome::{BiomeContext, BiomeProvider, ChunkBiomes};
use crate::carver::{Carver, ChunkPos, generate_carving_mask};
use crate::data::{DataError, WorldgenData};
use crate::density::Sampler;
use crate::state::{Anchors, RandomState};
use crate::stem::Stem;
use crate::volume::Volume;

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
    final_density: Sampler,
    aquifer_config: Option<Config>,
    chunk_surface_level: Sampler,
    extensions: SurfaceExtensions,
    carvers: BTreeMap<String, Carver>,
    biome_carvers: BTreeMap<String, Vec<String>>,
    pub(super) biomes: Box<dyn BiomeProvider>,
    /// The noise biome grids of the chunks asked for last, shared by neighbours.
    pub(super) grids: super::biomes::GridCache,
}

impl TerrainGenerator {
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
        let data = WorldgenData::new(vanilla_dir);
        let settings = NoiseSettings::parse(&*data.read("noise_settings", stem.noise_settings)?)?;
        let anchors = settings.anchors(stem.dimension);
        let state = Arc::new(RandomState::with_algorithm(
            data.clone(),
            seed,
            anchors,
            settings.algorithm,
        ));
        let router = Router::compile(&state, &settings.router)?;
        let biomes = (stem.biomes)(&BiomeContext {
            state: &state,
            climate: router.climate,
            vanilla_dir,
        })?;
        let (carvers, biome_carvers) = load_carvers(&data, biomes.possible())?;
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
        let anchors = self.anchors();
        let volume = Volume::new(
            [16, anchors.height as usize, 16],
            [cx * 16, anchors.min_y, cz * 16],
        );
        let aquifer = self.aquifer(&volume);
        let mut noise = NoiseChunk::new(volume, &self.final_density, aquifer);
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
        let mut chunk = ChunkBuffer::new(anchors.min_y, anchors.height as usize);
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

    /// The aquifer of the settings, or the disabled one, over the dimension's sea.
    fn aquifer(&self, volume: &Volume) -> Aquifer {
        let picker = Box::new(SeaFluidPicker::new(
            self.settings.sea_level,
            self.settings.default_fluid,
        ));
        let Some(config) = &self.aquifer_config else {
            return Aquifer::Disabled(picker);
        };
        Aquifer::Noise(Box::new(NoiseBasedAquifer::new(
            config.clone(),
            self.state.random_factory("minecraft:aquifer"),
            volume,
            picker,
        )))
    }

    /// The surface environment of one chunk: block biomes from the zoomed noise biomes.
    fn env(&self, cx: i32, cz: i32) -> Result<(Arc<SurfaceEnv>, Arc<ChunkBiomes>), DataError> {
        let biomes = Arc::new(self.chunk_biomes(cx, cz));
        let lookup = Arc::clone(&biomes);
        let surface = self.chunk_surface_level.clone();
        let env = Arc::new(SurfaceEnv::new(
            Arc::clone(&self.state),
            MaterialSystem::new(&self.state, self.settings.sea_level)?,
            Box::new(move |x, y, z| lookup.biome(x, y, z)),
            Box::new(move |x, z| surface.sample_value(x, 0, z)),
        ));
        Ok((env, biomes))
    }

    /// The carvers of the biome at a source chunk (its lowest corner, at Y 0).
    fn carvers_of(&self, source: ChunkPos) -> Vec<&Carver> {
        let biome = self.biome_at_quart((source.x * 16) >> 2, 0, (source.z * 16) >> 2);
        self.biome_carvers
            .get(&*biome)
            .into_iter()
            .flatten()
            .filter_map(|id| self.carvers.get(id))
            .collect()
    }
}
