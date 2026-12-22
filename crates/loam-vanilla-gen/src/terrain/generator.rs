//! `TerrainGenerator`: the `noise` status of the overworld, from a seed to the blocks of a
//! chunk: climate and biomes, carving mask, aquifer, ore veins, surface rules and stone.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde_json::Value;

use super::aquifer::{Aquifer, Config, NoiseBasedAquifer, SeaFluidPicker};
use super::material::{Loader, MaterialContext, MaterialRule, OreVeinRule, SurfaceEnv};
use super::surface::{MaterialSystem, SurfaceExtensions};
use super::{Block, Bound, ChunkBuffer, NoiseChunk, fill_chunk};
use crate::biome::{BiomeSource, ChunkBiomes, SearchMemory, TargetPoint};
use crate::carver::{Carver, ChunkPos, generate_carving_mask};
use crate::data::{DataError, WorldgenData};
use crate::density::{Sampler, compile};
use crate::state::{Anchors, RandomState};
use crate::structure::Beardifier;
use crate::volume::Volume;

/// The six climate functions, in the order of `Climate.Sampler`.
pub(super) struct Climate(pub(super) [Sampler; 6]);

impl Climate {
    /// The biome id at a quart position (`NoiseBiomeResolver.getNoiseBiome`).
    fn biome(&self, source: &BiomeSource, qx: i32, qy: i32, qz: i32) -> Arc<str> {
        let (x, y, z) = (qx << 2, qy << 2, qz << 2);
        let values = [0, 1, 2, 3, 4, 5].map(|i| self.0[i].sample_value(x, y, z));
        let target = TargetPoint::from_floats(values);
        Arc::from(source.find(target, &mut SearchMemory::default()))
    }
}

/// The overworld terrain of one seed.
pub struct TerrainGenerator {
    pub(super) seed: i64,
    data: WorldgenData,
    pub(super) state: Arc<RandomState>,
    pub(super) settings: Value,
    pub(super) final_density: Sampler,
    chunk_surface_level: Sampler,
    sea_level: i32,
    extensions: SurfaceExtensions,
    carvers: BTreeMap<String, Carver>,
    biome_carvers: BTreeMap<String, Vec<String>>,
    pub(super) climate: Arc<Climate>,
    pub(super) biome_source: Arc<BiomeSource>,
    /// The noise biome grids of the chunks asked for last, shared by neighbours.
    pub(super) grids: super::biomes::GridCache,
}

impl TerrainGenerator {
    /// The generator for `seed` over the extracted data in `vanilla_dir`.
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub fn new(vanilla_dir: &Path, seed: i64) -> Result<Self, DataError> {
        let data = WorldgenData::new(vanilla_dir);
        let state = Arc::new(RandomState::new(data.clone(), seed, Anchors::OVERWORLD));
        let settings = data.read("noise_settings", "overworld")?;
        let router = &settings["noise_router"];
        let sea_level = i32::try_from(settings["sea_level"].as_i64().unwrap_or(63))
            .map_err(|_| DataError::invalid("sea_level"))?;
        let function = |name: &str| compile(&state, &router[name]);
        let climate = Arc::new(Climate([
            function("temperature")?,
            function("vegetation")?,
            function("continents")?,
            function("erosion")?,
            function("depth")?,
            function("ridges")?,
        ]));
        let report = vanilla_dir.join("reports/biome_parameters/overworld.json");
        let text = std::fs::read_to_string(&report).map_err(|source| DataError::Read {
            path: report.clone(),
            source,
        })?;
        let json: Value = serde_json::from_str(&text).map_err(|source| DataError::Parse {
            path: report,
            source,
        })?;
        let biome_source = Arc::new(BiomeSource::from_report(&json)?);
        let (carvers, biome_carvers) = load_carvers(&data, &json)?;
        let chunk_surface_level = function("chunk_surface_level")?;
        Ok(Self {
            extensions: SurfaceExtensions::new(&state, sea_level)?,
            final_density: function("final_density")?,
            chunk_surface_level,
            seed,
            data,
            state,
            settings,
            sea_level,
            carvers,
            biome_carvers,
            climate,
            biome_source,
            grids: super::biomes::GridCache::default(),
        })
    }

    /// The biome at a quart position.
    #[must_use]
    pub fn biome_at_quart(&self, qx: i32, qy: i32, qz: i32) -> Arc<str> {
        self.climate.biome(&self.biome_source, qx, qy, qz)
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
        let anchors = Anchors::OVERWORLD;
        let volume = Volume::new(
            [16, anchors.height as usize, 16],
            [cx * 16, anchors.min_y, cz * 16],
        );
        let picker = SeaFluidPicker::new(anchors.sea_level, Block::new("minecraft:water"));
        let config = Config::from_json(&self.state, &self.settings["aquifers"])?;
        let aquifer = Aquifer::Noise(Box::new(NoiseBasedAquifer::new(
            config,
            self.state.random_factory("minecraft:aquifer"),
            &volume,
            Box::new(picker),
        )));
        let mut noise = NoiseChunk::with_beard(volume, &self.final_density, aquifer, beard);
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
        let (env, biomes) = self.env(cx, cz, anchors)?;
        let rule = Loader::new(&self.data, &self.state, &hook).load_rule("overworld")?;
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

    /// The surface environment of one chunk: block biomes from the zoomed noise biomes.
    fn env(
        &self,
        cx: i32,
        cz: i32,
        _anchors: Anchors,
    ) -> Result<(Arc<SurfaceEnv>, Arc<ChunkBiomes>), DataError> {
        let biomes = Arc::new(self.chunk_biomes(cx, cz));
        let lookup = Arc::clone(&biomes);
        let surface = self.chunk_surface_level.clone();
        let env = Arc::new(SurfaceEnv::new(
            Arc::clone(&self.state),
            MaterialSystem::new(&self.state, self.sea_level)?,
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

/// The carvers of every biome in the parameter report, read once.
fn load_carvers(data: &WorldgenData, report: &Value) -> Result<Carvers, DataError> {
    let mut carvers = BTreeMap::new();
    let mut by_biome = BTreeMap::new();
    let entries = report["biomes"].as_array().map_or(&[][..], Vec::as_slice);
    for entry in entries {
        let biome = entry["biome"].as_str().unwrap_or_default();
        if by_biome.contains_key(biome) {
            continue;
        }
        let ids: Vec<String> = data.read("biome", biome)?["carvers"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect();
        for id in &ids {
            if !carvers.contains_key(id) {
                carvers.insert(id.clone(), Carver::load(data, id)?);
            }
        }
        by_biome.insert(biome.to_owned(), ids);
    }
    Ok((carvers, by_biome))
}
