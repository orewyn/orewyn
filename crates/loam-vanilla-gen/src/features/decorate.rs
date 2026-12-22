//! `ChunkGenerator.applyBiomeDecoration`: the features of a chunk, step by step, from the
//! per-chunk decoration seed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use super::feature::Ctx;
use super::library::Library;
use super::placed::place_placed;
use super::region::{MIN_Y, Region};
use crate::data::DataError;
use crate::random::WorldgenRandom;

/// The features of one generation step, in the order the sorter gives.
struct Step {
    features: Vec<String>,
    index: BTreeMap<String, usize>,
}

/// The decoration of the overworld for one seed.
pub struct Decorator {
    lib: Arc<Library>,
    seed: i64,
    steps: Vec<Step>,
    /// The placed features of each biome, by step.
    biome_steps: BTreeMap<String, Vec<Vec<String>>>,
}

type Node = (usize, usize);

/// `Graph.depthFirstSearch`: true when a cycle is found.
fn dfs(
    edges: &BTreeMap<Node, BTreeSet<Node>>,
    discovered: &mut BTreeSet<Node>,
    visiting: &mut BTreeSet<Node>,
    out: &mut Vec<Node>,
    current: Node,
) -> bool {
    if discovered.contains(&current) {
        return false;
    }
    if visiting.contains(&current) {
        return true;
    }
    visiting.insert(current);
    if let Some(next) = edges.get(&current) {
        for n in next {
            if dfs(edges, discovered, visiting, out, *n) {
                return true;
            }
        }
    }
    visiting.remove(&current);
    discovered.insert(current);
    out.push(current);
    false
}

impl Decorator {
    /// Builds the sorted feature steps over the biomes of the overworld parameter list.
    ///
    /// # Errors
    /// When the data is missing, malformed or the feature order has a cycle.
    pub fn new(vanilla_dir: &Path, lib: Arc<Library>, seed: i64) -> Result<Self, DataError> {
        let path = vanilla_dir.join("reports/biome_parameters/overworld.json");
        let text = std::fs::read_to_string(&path).map_err(|source| DataError::Read {
            path: path.clone(),
            source,
        })?;
        let report: serde_json::Value =
            serde_json::from_str(&text).map_err(|source| DataError::Parse { path, source })?;
        let mut biomes: Vec<String> = Vec::new();
        for e in report["biomes"].as_array().into_iter().flatten() {
            let name = e["biome"].as_str().unwrap_or_default().to_owned();
            if !biomes.contains(&name) {
                biomes.push(name);
            }
        }
        let mut biome_steps = BTreeMap::new();
        for b in &biomes {
            biome_steps.insert(b.clone(), lib.biome_features(b)?);
        }
        let steps = sort(&biomes, &biome_steps)?;
        Ok(Self {
            lib,
            seed,
            steps,
            biome_steps,
        })
    }

    /// The library.
    #[must_use]
    pub fn library(&self) -> &Library {
        &self.lib
    }

    /// Decorates chunk `(cx, cz)`: `biomes` are the distinct biomes of the 3 by 3 chunks around it.
    ///
    /// # Errors
    /// When a placed feature's data is missing or malformed.
    pub fn decorate(
        &self,
        region: &mut Region,
        (cx, cz): (i32, i32),
        biomes: &[Arc<str>],
    ) -> Result<(), DataError> {
        region.center = (cx, cz);
        let origin = [cx * 16, MIN_Y, cz * 16];
        let mut random = WorldgenRandom::new(0);
        let decoration_seed = random.set_decoration_seed(self.seed, origin[0], origin[2]);
        for (step_index, step) in self.steps.iter().enumerate() {
            let mut wanted: BTreeSet<usize> = BTreeSet::new();
            for biome in biomes {
                let Some(lists) = self.biome_steps.get(&**biome) else {
                    continue;
                };
                for name in lists.get(step_index).into_iter().flatten() {
                    if let Some(i) = step.index.get(name) {
                        wanted.insert(*i);
                    }
                }
            }
            for index in wanted {
                let name = &step.features[index];
                random.set_feature_seed(decoration_seed, index as i32, step_index as i32);
                let placed = self.lib.placed(name)?;
                let mut ctx = Ctx {
                    region,
                    random: &mut random,
                    lib: &self.lib,
                };
                place_placed(&mut ctx, &placed, origin, Some(name));
            }
        }
        Ok(())
    }
}

/// `FeatureSorter.buildFeaturesPerStep`.
fn sort(
    biomes: &[String],
    steps: &BTreeMap<String, Vec<Vec<String>>>,
) -> Result<Vec<Step>, DataError> {
    let mut index_of: BTreeMap<String, usize> = BTreeMap::new();
    let mut names: Vec<String> = Vec::new();
    let mut edges: BTreeMap<Node, BTreeSet<Node>> = BTreeMap::new();
    let mut max_step = 0;
    for biome in biomes {
        let lists = &steps[biome];
        max_step = max_step.max(lists.len());
        let mut list: Vec<Node> = Vec::new();
        for (step, features) in lists.iter().enumerate() {
            for f in features {
                let next = names.len();
                let id = *index_of.entry(f.clone()).or_insert_with(|| {
                    names.push(f.clone());
                    next
                });
                list.push((step, id));
            }
        }
        for (i, node) in list.iter().enumerate() {
            let entry = edges.entry(*node).or_default();
            if i + 1 < list.len() {
                entry.insert(list[i + 1]);
            }
        }
    }
    let mut discovered = BTreeSet::new();
    let mut visiting = BTreeSet::new();
    let mut sorted = Vec::new();
    for node in edges.keys() {
        if dfs(&edges, &mut discovered, &mut visiting, &mut sorted, *node) {
            return Err(DataError::invalid("feature order cycle found"));
        }
    }
    sorted.reverse();
    Ok((0..max_step)
        .map(|step| {
            let features: Vec<String> = sorted
                .iter()
                .filter(|n| n.0 == step)
                .map(|n| names[n.1].clone())
                .collect();
            let index = features
                .iter()
                .enumerate()
                .map(|(i, f)| (f.clone(), i))
                .collect();
            Step { features, index }
        })
        .collect())
}
