//! `ChunkGenerator.applyBiomeDecoration`: the features of a chunk, step by step, from the
//! per-chunk decoration seed.

use crate::vanilla::worldgen::math::java;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_shared::world::preset::Flat;

use super::feature::Ctx;
use super::library::Library;
use super::placed::place_placed;
use super::region::Region;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::random::WorldgenRandom;
use crate::vanilla::worldgen::structure::{Placed, place_in_chunk};

/// The number of `GenerationStep.Decoration` values: structures may sit in a step that has
/// no feature.
const STRUCTURE_STEPS: usize = 11;

/// The features of one generation step, in the order the sorter gives.
struct Step {
    features: Vec<String>,
    index: BTreeMap<String, usize>,
}

/// The decoration of one dimension for one seed.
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
    /// Builds the sorted feature steps over `biomes`, the possible biomes of the dimension's
    /// biome source in its order.
    ///
    /// # Errors
    /// When the data is missing, malformed or the feature order has a cycle.
    pub fn new(biomes: &[String], lib: Arc<Library>, seed: i64) -> Result<Self, DataError> {
        Self::for_world(biomes, lib, seed, None)
    }

    /// [`Self::new`], with what the settings of a flat world change.
    ///
    /// # Errors
    /// As [`Self::new`].
    pub fn for_world(
        biomes: &[String],
        lib: Arc<Library>,
        seed: i64,
        flat: Option<&Flat>,
    ) -> Result<Self, DataError> {
        let mut biome_steps = BTreeMap::new();
        for b in biomes {
            let mut lists = lib.biome_features(b)?;
            if let Some(flat) = flat {
                lists = super::flat::adjust(flat, &lists);
            }
            biome_steps.insert(b.clone(), lists);
        }
        let steps = sort(biomes, &biome_steps)?;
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
        structures: &[Placed],
    ) -> Result<(), DataError> {
        region.begin((cx, cz));
        let origin = [cx * 16, region.min_y(), cz * 16];
        let mut random = WorldgenRandom::new(0);
        let decoration_seed = random.set_decoration_seed(self.seed, origin[0], origin[2]);
        for step_index in 0..STRUCTURE_STEPS.max(self.steps.len()) {
            for placed in structures.iter().filter(|p| p.step == step_index) {
                random.set_feature_seed(
                    decoration_seed,
                    java::count(placed.index),
                    java::count(step_index),
                );
                for start in &placed.starts {
                    let mut ctx = Ctx {
                        region,
                        random: &mut random,
                        lib: &self.lib,
                    };
                    place_in_chunk(start, &mut ctx, (cx, cz))?;
                }
            }
            let Some(step) = self.steps.get(step_index) else {
                continue;
            };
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
                random.set_feature_seed(
                    decoration_seed,
                    java::count(index),
                    java::count(step_index),
                );
                // Data that is not ported yet (a predicate or provider of a later track) costs
                // that feature, not the chunk; the parity check lists it.
                let placed = match self.lib.placed(name) {
                    Ok(placed) => placed,
                    Err(e) => {
                        self.lib.note_unsupported(&e.to_string());
                        continue;
                    }
                };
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
