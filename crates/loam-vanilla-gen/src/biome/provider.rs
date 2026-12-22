//! `BiomeSource`: where the noise biomes of a dimension come from. The overworld and the Nether
//! search a climate parameter list; another source implements [`BiomeProvider`] and is named in
//! a [`Stem`](crate::stem::Stem).

use std::path::Path;
use std::sync::Arc;

use serde_json::Value;

use super::{BiomeSource, SearchMemory, TargetPoint};
use crate::data::{DataError, WorldgenData};
use crate::density::{Sampler, compile};
use crate::state::RandomState;
use crate::volume::Volume;

/// The noise biomes of one seed.
pub trait BiomeProvider {
    /// `getNoiseBiome` at a quart position: the point path.
    fn biome(&self, qx: i32, qy: i32, qz: i32) -> Arc<str>;

    /// The biomes at the points of `volume`, whose steps are quarts, in the volume's index order:
    /// the batch path, which vanilla rounds differently from the point path.
    fn grid(&self, volume: &Volume) -> Vec<Arc<str>>;

    /// `possibleBiomes()`: every biome that the source can give, once, in vanilla's order.
    fn possible(&self) -> &[String];
}

/// What a biome source is made from.
pub struct BiomeContext<'a> {
    /// The seed's noises.
    pub state: &'a RandomState,
    /// The noise router of the noise settings.
    pub router: &'a Value,
    /// `data/vanilla/<version>`.
    pub vanilla_dir: &'a Path,
}

/// Makes the biome source of a stem.
pub type BiomeSourceFactory = fn(&BiomeContext<'_>) -> Result<Box<dyn BiomeProvider>, DataError>;

/// `MultiNoiseBiomeSource`: six climate functions and a parameter list.
pub struct MultiNoise {
    climate: [Sampler; 6],
    source: BiomeSource,
    possible: Vec<String>,
}

impl MultiNoise {
    /// The source of the parameter list `preset` in the biome parameter reports.
    ///
    /// # Errors
    /// When the report or a climate function is missing or malformed.
    pub fn load(context: &BiomeContext<'_>, preset: &str) -> Result<Self, DataError> {
        let function = |name: &str| compile(context.state, &context.router[name]);
        let climate = [
            function("temperature")?,
            function("vegetation")?,
            function("continents")?,
            function("erosion")?,
            function("depth")?,
            function("ridges")?,
        ];
        let report = WorldgenData::biome_parameters(context.vanilla_dir, preset)?;
        let mut possible: Vec<String> = Vec::new();
        for entry in report["biomes"].as_array().into_iter().flatten() {
            let name = entry["biome"].as_str().unwrap_or_default();
            if !possible.iter().any(|p| p == name) {
                possible.push(name.to_owned());
            }
        }
        Ok(Self {
            climate,
            source: BiomeSource::from_report(&report)?,
            possible,
        })
    }

    fn find(&self, climate: [f32; 6]) -> Arc<str> {
        let target = TargetPoint::from_floats(climate);
        Arc::from(self.source.find(target, &mut SearchMemory::default()))
    }
}

impl BiomeProvider for MultiNoise {
    fn biome(&self, qx: i32, qy: i32, qz: i32) -> Arc<str> {
        let (x, y, z) = (qx << 2, qy << 2, qz << 2);
        self.find([0, 1, 2, 3, 4, 5].map(|i| self.climate[i].sample_value(x, y, z)))
    }

    fn grid(&self, volume: &Volume) -> Vec<Arc<str>> {
        let values = self.climate.each_ref().map(|sampler| {
            let mut out = vec![0.0; volume.size()];
            sampler.sample_volume(&mut out, volume);
            out
        });
        (0..volume.size())
            .map(|i| self.find([0, 1, 2, 3, 4, 5].map(|k| values[k][i])))
            .collect()
    }

    fn possible(&self) -> &[String] {
        &self.possible
    }
}
