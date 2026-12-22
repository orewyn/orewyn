//! `TerrainGenerator`: the `noise` status of a dimension, from a seed to the blocks of a
//! chunk: climate and biomes, carving mask, aquifer, ore veins, surface rules and stone.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;

use super::aquifer::{Aquifer, Config, NoiseBasedAquifer, SeaFluidPicker};
use super::material::{Loader, MaterialContext, MaterialRule, OreVeinRule, SurfaceEnv};
use super::surface::{MaterialSystem, SurfaceExtensions};
use super::{Bound, ChunkBuffer, NoiseChunk, NoiseSettings, fill_chunk};
use crate::biome::{BiomeContext, BiomeProvider, ChunkBiomes};
use crate::carver::{Carver, ChunkPos, generate_carving_mask};
use crate::data::{DataError, WorldgenData, ids};
use crate::density::{Sampler, compile};
use crate::state::{Anchors, RandomState};
use crate::stem::Stem;
use crate::volume::Volume;

/// The terrain of one dimension and seed.
pub struct TerrainGenerator {
    pub(super) seed: i64,
    data: WorldgenData,
    pub(super) state: Arc<RandomState>,
    pub(super) stem: Stem,
    pub(super) settings: NoiseSettings,
    final_density: Sampler,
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
        let settings = NoiseSettings::parse(&data.read("noise_settings", stem.noise_settings)?)?;
        let anchors = settings.anchors(stem.dimension);
        let state = Arc::new(RandomState::with_algorithm(
            data.clone(),
            seed,
            anchors,
            settings.algorithm,
        ));
        let function = |name: &str| compile(&state, &settings.router[name]);
        let biomes = (stem.biomes)(&BiomeContext {
            state: &state,
            router: &settings.router,
            vanilla_dir,
        })?;
        let (carvers, biome_carvers) = load_carvers(&data, biomes.possible())?;
        Ok(Self {
            extensions: SurfaceExtensions::new(&state, settings.sea_level)?,
            final_density: function("final_density")?,
            chunk_surface_level: function("chunk_surface_level")?,
            seed,
            data,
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
        let aquifer = self.aquifer(&volume)?;
        let mut noise = NoiseChunk::new(volume, &self.final_density, aquifer);
        let carving = generate_carving_mask(
            self.seed,
            ChunkPos { x: cx, z: cz },
            anchors,
            (anchors.min_y, anchors.min_y + anchors.height - 1),
            7,
            |source| self.carvers_of(source),
        );
        let hook = |ty: &str, json: &Value| -> Result<Option<Box<dyn MaterialRule>>, DataError> {
            if ty != "ore_vein" {
                return Ok(None);
            }
            let rule = OreVeinRule::from_json(&self.state, json, volume)?;
            Ok(Some(Box::new(rule)))
        };
        let (env, biomes) = self.env(cx, cz)?;
        let rule =
            Loader::new(&self.data, &self.state, &hook).rule(&self.settings.material_rule)?;
        let mut ctx = MaterialContext::with_env(Arc::clone(&env));
        let surface = Volume::new([16, 1, 16], [cx * 16, 0, cz * 16]);
        let levels = Bound::sample_volume(&self.chunk_surface_level, &surface);
        ctx.set_preliminary_surface(levels, surface);
        let mut evaluator = rule.compile(&mut ctx);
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
    fn aquifer(&self, volume: &Volume) -> Result<Aquifer, DataError> {
        let picker = Box::new(SeaFluidPicker::new(
            self.settings.sea_level,
            self.settings.default_fluid.clone(),
        ));
        let Some(json) = &self.settings.aquifers else {
            return Ok(Aquifer::Disabled(picker));
        };
        Ok(Aquifer::Noise(Box::new(NoiseBasedAquifer::new(
            Config::from_json(&self.state, json)?,
            self.state.random_factory("minecraft:aquifer"),
            volume,
            picker,
        ))))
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

type Carvers = (BTreeMap<String, Carver>, BTreeMap<String, Vec<String>>);

/// The carvers of every biome that the source can give, read once.
fn load_carvers(data: &WorldgenData, biomes: &[String]) -> Result<Carvers, DataError> {
    let mut carvers = BTreeMap::new();
    let mut by_biome = BTreeMap::new();
    for biome in biomes {
        let names = ids(&data.read("biome", biome)?["carvers"]);
        for id in &names {
            if !carvers.contains_key(id) {
                carvers.insert(id.clone(), Carver::load(data, id)?);
            }
        }
        by_biome.insert(biome.clone(), names);
    }
    Ok((carvers, by_biome))
}
