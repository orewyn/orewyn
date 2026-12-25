//! `tryGenerateStartInChunk`: which structure of a set starts in a chunk. The set draws
//! among its structures by weight until one can start.

use std::collections::BTreeSet;
use std::rc::Rc;

use super::context::{Context, Detail};
use super::generate::{Made, generate};
use super::placement::large_feature_random;
use super::world::{Start, WorldStructures};
use crate::vanilla::worldgen::biome::BiomeFilter;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::random::RandomSource;
use crate::vanilla::worldgen::terrain::TerrainGenerator;

impl WorldStructures {
    /// The structures of set `set` in the order in which `chunk` tries them. The draws do
    /// not depend on which of them can start, so the order is known before any is tried.
    fn order(&self, terrain: &TerrainGenerator, set: usize, chunk: (i32, i32)) -> Vec<usize> {
        let Some(s) = self.catalog.sets.get(set) else {
            return Vec::new();
        };
        let mut options = s.structures.clone();
        let mut random = large_feature_random(terrain.seed(), chunk.0, chunk.1);
        let mut total: i32 = options.iter().map(|o| o.1).sum();
        let mut order = Vec::with_capacity(options.len());
        while !options.is_empty() {
            let index = if s.structures.len() == 1 {
                0
            } else {
                let mut choice = random.next_int_bounded(total);
                let chosen = |o: &(usize, i32)| {
                    choice -= o.1;
                    choice < 0
                };
                options.iter().position(chosen).unwrap_or(0)
            };
            let (structure, weight) = options.remove(index);
            total -= weight;
            order.push(structure);
        }
        order
    }

    /// Whether the dimension can give a biome of some structure of set `set`
    /// (`possibleStructureSets`). Vanilla tries no other set there, so a search must not
    /// ask it for ring positions.
    pub(super) fn possible(&self, terrain: &TerrainGenerator, set: usize) -> bool {
        let biomes = terrain.possible_biomes();
        self.catalog.sets.get(set).is_some_and(|s| {
            terrain.allows_structure_set(&s.id)
                && s.structures.iter().any(|&(structure, _)| {
                    let def = self.catalog.structures.get(structure);
                    def.is_some_and(|d| biomes.iter().any(|b| d.biomes.contains(b)))
                })
        })
    }

    /// The biomes of `structure` as a filter of the terrain's biome source, made once.
    fn filter(
        &self,
        terrain: &TerrainGenerator,
        structure: usize,
        biomes: &BTreeSet<String>,
    ) -> Rc<BiomeFilter> {
        let mut filters = self.filters.borrow_mut();
        let made = filters
            .entry(structure)
            .or_insert_with(|| Rc::new(terrain.biome_filter(biomes)));
        Rc::clone(made)
    }

    /// Tries to start `structure` in `chunk`, as far as `detail` asks.
    fn try_start(
        &self,
        terrain: &TerrainGenerator,
        structure: usize,
        chunk: (i32, i32),
        detail: Detail,
    ) -> Result<Option<Made>, DataError> {
        let Some(def) = self.catalog.structures.get(structure) else {
            return Ok(None);
        };
        let ctx = Context {
            terrain,
            heights: &self.heights,
            library: &self.library,
            biomes: &def.biomes,
            filter: &self.filter(terrain, structure, &def.biomes),
            detail,
        };
        generate(&ctx, def, chunk)
    }

    /// A start of `structure` in `chunk` whatever the biomes there are, as `/place
    /// structure` makes one; `None` where the structure has no room there.
    ///
    /// # Errors
    /// When the data is malformed.
    pub fn start_anywhere(
        &self,
        terrain: &TerrainGenerator,
        structure: usize,
        chunk: (i32, i32),
    ) -> Result<Option<Start>, DataError> {
        let Some(def) = self.catalog.structures.get(structure) else {
            return Ok(None);
        };
        // Every biome the dimension can give counts as one of the structure's. The filter is
        // not kept: world generation must go on with the structure's own.
        let biomes: BTreeSet<String> = terrain.possible_biomes().iter().cloned().collect();
        let ctx = Context {
            terrain,
            heights: &self.heights,
            library: &self.library,
            biomes: &biomes,
            filter: &terrain.biome_filter(&biomes),
            detail: Detail::Pieces,
        };
        Ok(generate(&ctx, def, chunk)?.map(|made| Start {
            // A placed start belongs to no set.
            set: usize::MAX,
            structure,
            chunk,
            pieces: made.pieces,
            after_place: made.after_place,
            bounds: std::cell::OnceCell::new(),
        }))
    }

    /// The generation point of `structure` in `chunk`, for a type whose pieces are not built.
    #[cfg(test)]
    pub(super) fn generation_point(
        &self,
        terrain: &TerrainGenerator,
        structure: usize,
        chunk: (i32, i32),
    ) -> Result<Option<[i32; 3]>, DataError> {
        let made = self.try_start(terrain, structure, chunk, Detail::Point)?;
        Ok(made.and_then(|m| m.point))
    }

    /// The start of set `set` in `chunk`, with its pieces.
    ///
    /// # Errors
    /// When the data is malformed.
    pub fn start(
        &self,
        terrain: &TerrainGenerator,
        set: usize,
        chunk: (i32, i32),
    ) -> Result<Option<Start>, DataError> {
        if !self.possible(terrain, set) || !self.is_structure_chunk(terrain, set, chunk) {
            return Ok(None);
        }
        for structure in self.order(terrain, set, chunk) {
            if let Some(made) = self.try_start(terrain, structure, chunk, Detail::Pieces)? {
                return Ok(Some(Start {
                    set,
                    structure,
                    chunk,
                    pieces: made.pieces,
                    after_place: made.after_place,
                    bounds: std::cell::OnceCell::new(),
                }));
            }
        }
        Ok(None)
    }

    /// Whether [`Self::start`] of set `set` in `chunk` is a start of `structure`, without
    /// its pieces. A search asks this of every candidate chunk, and nearly all of them
    /// fail, so `structure` is tried first and the ones drawn before it only if it can
    /// start.
    ///
    /// # Errors
    /// When the data is malformed.
    pub fn starts_with(
        &self,
        terrain: &TerrainGenerator,
        set: usize,
        structure: usize,
        chunk: (i32, i32),
    ) -> Result<bool, DataError> {
        if !self.possible(terrain, set) || !self.is_structure_chunk(terrain, set, chunk) {
            return Ok(false);
        }
        let order = self.order(terrain, set, chunk);
        let Some(drawn) = order.iter().position(|s| *s == structure) else {
            return Ok(false);
        };
        let can_start = |s: usize| {
            self.try_start(terrain, s, chunk, Detail::Point)
                .map(|made| made.is_some())
        };
        if !can_start(structure)? {
            return Ok(false);
        }
        for &earlier in &order[..drawn] {
            if can_start(earlier)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
