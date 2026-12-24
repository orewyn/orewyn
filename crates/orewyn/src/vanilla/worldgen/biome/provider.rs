//! `BiomeSource`: where the noise biomes of a dimension come from. The overworld and the Nether
//! search a climate parameter list; another source implements [`BiomeProvider`] and is named in
//! a [`Stem`](crate::vanilla::worldgen::stem::Stem).

use std::path::Path;
use std::sync::Arc;

use super::column::ColumnMemory;
use super::{BiomeSource, SearchMemory, TargetPoint};
use crate::vanilla::worldgen::data::{DataError, WorldgenData};
use crate::vanilla::worldgen::density::Sampler;
use crate::vanilla::worldgen::state::RandomState;
use crate::vanilla::worldgen::volume::Volume;

/// The noise biomes of one seed.
pub trait BiomeProvider {
    /// `getNoiseBiome` at a quart position: the point path.
    fn biome(&self, qx: i32, qy: i32, qz: i32) -> Arc<str>;

    /// [`Self::biome`], keeping the search memory between calls as one vanilla thread does,
    /// which decides ties. Sources without a search tree ignore it.
    fn biome_remembering(&self, qx: i32, qy: i32, qz: i32, _memory: &mut SearchMemory) -> Arc<str> {
        self.biome(qx, qy, qz)
    }

    /// The climate functions and the search tree, for a source that searches one, so that
    /// lookups can share their work.
    fn climate_search(&self) -> Option<(&[Sampler; 6], &BiomeSource)> {
        None
    }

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
    /// The six climate functions of the noise router, in the order of `Climate.Sampler`,
    /// compiled into one graph with the terrain functions.
    pub climate: [Sampler; 6],
    /// `data/vanilla/<version>`.
    pub vanilla_dir: &'a Path,
}

/// Makes the biome source of a stem.
pub type BiomeSourceFactory = fn(&BiomeContext<'_>) -> Result<Box<dyn BiomeProvider>, DataError>;

/// Quarts of a chunk section along one axis.
const SECTION: usize = 4;

/// `MultiNoiseBiomeSource`: six climate functions and a parameter list.
pub struct MultiNoise {
    climate: [Sampler; 6],
    source: Arc<BiomeSource>,
    possible: Vec<String>,
}

impl MultiNoise {
    /// The source of the parameter list `preset` in the biome parameter reports.
    ///
    /// # Errors
    /// When the report or a climate function is missing or malformed.
    pub fn load(context: &BiomeContext<'_>, preset: &str) -> Result<Self, DataError> {
        // One source for the generators of every worker and seed: it depends only on the report.
        let report = WorldgenData::biome_parameters(context.vanilla_dir, preset);
        let source = BiomeSource::shared(&report)?;
        let mut possible: Vec<String> = Vec::new();
        for name in source.biomes() {
            if !possible.iter().any(|p| **p == **name) {
                possible.push(name.to_string());
            }
        }
        Ok(Self {
            climate: context.climate.clone(),
            source,
            possible,
        })
    }
}

impl MultiNoise {
    /// The nearest leaf of each point of `volume` and its distance, in index order.
    fn nearest_leaves(
        &self,
        volume: &Volume,
        target: impl Fn(usize) -> TargetPoint,
    ) -> Vec<(usize, i64)> {
        let (mut last, mut column) = (SearchMemory::default(), ColumnMemory::default());
        let mut found = Vec::with_capacity(volume.size());
        // The index runs along Y first, so a column is a run of `size_y` points.
        for start in (0..volume.size()).step_by(volume.size_y.max(1)) {
            let rows = start..start + volume.size_y;
            let first = target(start).array();
            // Only the depth may differ, or the column has no shared answer.
            let flat = rows.clone().all(|i| {
                let mut other = target(i).array();
                other[4] = first[4];
                other == first
            });
            let depths = rows.clone().map(|i| target(i).values[4]);
            if !(flat && self.source.column(first, depths, &mut column, &mut found)) {
                found.extend(rows.map(|i| self.source.nearest(target(i), &mut last)));
            }
        }
        found
    }
}

impl BiomeProvider for MultiNoise {
    fn climate_search(&self) -> Option<(&[Sampler; 6], &BiomeSource)> {
        Some((&self.climate, &self.source))
    }

    fn biome(&self, qx: i32, qy: i32, qz: i32) -> Arc<str> {
        self.biome_remembering(qx, qy, qz, &mut SearchMemory::default())
    }

    fn biome_remembering(&self, qx: i32, qy: i32, qz: i32, memory: &mut SearchMemory) -> Arc<str> {
        let (x, y, z) = (qx << 2, qy << 2, qz << 2);
        let target = TargetPoint::from_floats(Sampler::sample_values(&self.climate, x, y, z));
        Arc::from(self.source.find(target, memory))
    }

    fn grid(&self, volume: &Volume) -> Vec<Arc<str>> {
        let values = Sampler::sample_volumes(&self.climate, volume);
        let target = |i| TargetPoint::from_floats([0, 1, 2, 3, 4, 5].map(|k| values[k][i]));
        let found = self.nearest_leaves(volume, target);
        // Vanilla asks for the biomes of a chunk a chunk section at a time, then along X, Y
        // and Z, and the answer before decides an exact tie.
        let mut out = vec![None; volume.size()];
        let mut last = None;
        for section in (0..volume.size_y).step_by(SECTION) {
            for x in 0..volume.size_x {
                for y in section..volume.size_y.min(section + SECTION) {
                    for z in 0..volume.size_z {
                        let i = volume.index(x, y, z);
                        let leaf = self.source.prefer(last, found[i], target(i));
                        last = Some(leaf);
                        out[i] = Some(Arc::clone(self.source.biome_of(leaf)));
                    }
                }
            }
        }
        out.into_iter().flatten().collect()
    }

    fn possible(&self) -> &[String] {
        &self.possible
    }
}
