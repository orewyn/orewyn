//! `FeatureWorld`: terrain chunks and their decoration, for the parity check and for callers
//! that generate whole areas.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use super::decorate::Decorator;
use super::library::Library;
use super::promote::promote;
use super::region::{ChunkData, LEVEL_RANDOM, Region, Shared};
use super::registry::{State, StateRegistry};
use crate::worldgen::biome::ChunkBiomes;
use crate::worldgen::data::{DataError, WorldgenData};
use crate::worldgen::stem::Stem;
use crate::worldgen::structure::{Beardifier, WorldStructures};
use crate::worldgen::terrain::{Block, ChunkBuffer, TerrainGenerator};

pub mod alone;

/// The library of each data directory: the block states, the tags and the features read so
/// far depend only on the files, so the worlds of every worker and seed share them
/// ([ADR 0266](../../../../../docs/adr/0266-tables-are-shared-and-chunks-are-packed.md)).
static LIBRARIES: crate::worldgen::shared::Shared<PathBuf, Library> =
    crate::worldgen::shared::Shared::new();

/// The library of a data directory, read once for every user of it.
///
/// # Errors
/// When the data is missing or malformed.
pub fn library_of(vanilla_dir: &Path) -> Result<Arc<Library>, DataError> {
    LIBRARIES.get(&vanilla_dir.to_path_buf(), || {
        let shared = Arc::new(Shared::load(vanilla_dir)?);
        Ok::<_, DataError>(Library::new(shared, WorldgenData::new(vanilla_dir)))
    })
}

/// Terrain chunks and the decoration written into them.
pub struct FeatureWorld {
    terrain: TerrainGenerator,
    decorator: Decorator,
    region: Region,
    /// The distinct biomes of each generated chunk.
    biomes: BTreeMap<(i32, i32), Vec<Arc<str>>>,
    decorated: BTreeSet<(i32, i32)>,
    /// The structures of the seed, in a world that has them.
    structures: Option<Rc<WorldStructures>>,
}

impl FeatureWorld {
    /// An overworld of one seed over the extracted data in `vanilla_dir`.
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub fn new(vanilla_dir: &Path, seed: i64) -> Result<Self, DataError> {
        Self::for_stem(vanilla_dir, Stem::OVERWORLD, seed)
    }

    /// A world of the dimension of `stem`.
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub fn for_stem(vanilla_dir: &Path, stem: Stem, seed: i64) -> Result<Self, DataError> {
        let lib = library_of(vanilla_dir)?;
        let shared = Arc::clone(&lib.shared);
        let terrain = TerrainGenerator::for_stem(vanilla_dir, stem, seed)?;
        let mut region = Region::new(shared, seed, stem.dimension, terrain.anchors());
        region.set_level_random(terrain.random_factory(LEVEL_RANDOM));
        Ok(Self {
            decorator: Decorator::new(terrain.possible_biomes(), lib, seed)?,
            region,
            terrain,
            biomes: BTreeMap::new(),
            decorated: BTreeSet::new(),
            structures: None,
        })
    }

    /// Makes the world one with structures: the terrain adapts around them and decoration
    /// places their pieces.
    pub fn set_structures(&mut self, structures: Rc<WorldStructures>) {
        self.structures = Some(structures);
    }

    /// Makes structure pieces behave as vanilla's in the order in which this world decorates
    /// ([`Region::remember_placements`]).
    pub fn remember_placements(&mut self) {
        self.region.remember_placements();
    }

    /// The chunks that the last call worked on.
    #[must_use]
    pub fn region(&self) -> &Region {
        &self.region
    }

    /// The decorator.
    #[must_use]
    pub fn decorator(&self) -> &Decorator {
        &self.decorator
    }

    fn ensure_terrain(&mut self, pos: (i32, i32)) -> Result<(), DataError> {
        if self.region.chunk(pos).is_some() {
            return Ok(());
        }
        let beard = match &self.structures {
            Some(s) => {
                let near = s.references(&self.terrain, pos)?;
                Beardifier::for_chunk(s.catalog(), &near, pos)
            }
            None => None,
        };
        let (buffer, biomes) = self
            .terrain
            .generate_bearded(pos.0, pos.1, beard.as_ref())?;
        self.insert_terrain(pos, &buffer, biomes);
        Ok(())
    }

    fn insert_terrain(&mut self, pos: (i32, i32), buffer: &ChunkBuffer, biomes: Arc<ChunkBiomes>) {
        let chunk = self.undecorated(pos, buffer, biomes);
        self.insert_chunk(pos, chunk);
    }

    fn insert_chunk(&mut self, pos: (i32, i32), chunk: ChunkData) {
        self.biomes.insert(pos, chunk.biomes().distinct());
        self.region.insert(pos, chunk);
    }

    /// The terrain of the chunk at `pos` as decoration reads and writes it.
    #[must_use]
    pub fn undecorated(
        &self,
        pos: (i32, i32),
        buffer: &ChunkBuffer,
        biomes: Arc<ChunkBiomes>,
    ) -> ChunkData {
        let registry = &self.region.shared.registry;
        let mut states: Vec<State> = Vec::new();
        let air = registry.default_state("minecraft:air").unwrap_or(0);
        // Terrain has few different blocks, in long runs: parse each once for the chunk.
        let mut known: Vec<(Block, State)> = Vec::new();
        let mut last = (Block::air(), air);
        for y in self.region.min_y()..=self.region.max_y() {
            for z in 0..16 {
                for x in 0..16 {
                    let block = buffer.get(pos.0 * 16 + x, y, pos.1 * 16 + z);
                    if block != last.0 {
                        let found = known.iter().find(|(b, _)| *b == block).map(|(_, s)| *s);
                        let state = found.unwrap_or_else(|| {
                            let state = registry.parse(block.as_str()).unwrap_or(air);
                            known.push((block, state));
                            state
                        });
                        last = (block, state);
                    }
                    states.push(last.1);
                }
            }
        }
        ChunkData::new(states, biomes)
    }

    /// The terrain generator under the decoration.
    #[must_use]
    pub fn terrain(&self) -> &TerrainGenerator {
        &self.terrain
    }

    /// Generates and decorates chunk `(cx, cz)` and everything it needs: the terrain of the 5 by 5
    /// chunks around it and the decoration of the 3 by 3 chunks around it, which writes into it.
    ///
    /// # Errors
    /// When the data of a feature is missing or malformed.
    pub fn generate(&mut self, cx: i32, cz: i32) -> Result<(), DataError> {
        for dz in -2..=2 {
            for dx in -2..=2 {
                self.ensure_terrain((cx + dx, cz + dz))?;
            }
        }
        // X outside, z inside: the order in which the vanilla server's chunks match. Blobs that
        // cross a chunk border depend on which chunk decorates first.
        for dx in -1..=1 {
            for dz in -1..=1 {
                self.decorate_chunk(cx + dx, cz + dz)?;
            }
        }
        // Every chunk that writes into this one has decorated, so it is promoted to full.
        promote(&mut self.region, (cx, cz));
        Ok(())
    }

    /// Decorates chunk `(cx, cz)` once, over the terrain of the 3 by 3 chunks around it, which it
    /// reads and writes. A caller that replays another order than [`Self::generate`]'s calls this.
    ///
    /// # Errors
    /// When the data of a feature is missing or malformed.
    pub fn decorate_chunk(&mut self, cx: i32, cz: i32) -> Result<(), DataError> {
        if self.decorated.contains(&(cx, cz)) {
            return Ok(());
        }
        for oz in -1..=1 {
            for ox in -1..=1 {
                self.ensure_terrain((cx + ox, cz + oz))?;
            }
        }
        let mut distinct: Vec<Arc<str>> = Vec::new();
        for oz in -1..=1 {
            for ox in -1..=1 {
                for b in &self.biomes[&(cx + ox, cz + oz)] {
                    if !distinct.iter().any(|d| **d == **b) {
                        distinct.push(Arc::clone(b));
                    }
                }
            }
        }
        let placed = match &self.structures {
            Some(s) => s.placed(&self.terrain, (cx, cz))?,
            None => Vec::new(),
        };
        self.decorator
            .decorate(&mut self.region, (cx, cz), &distinct, &placed)?;
        self.decorated.insert((cx, cz));
        Ok(())
    }

    /// Drops the chunks that `keep` refuses, with what is known about them.
    pub fn retain(&mut self, keep: impl Fn((i32, i32)) -> bool) {
        self.region.retain(&keep);
        self.biomes.retain(|p, _| keep(*p));
        self.decorated.retain(|p| keep(*p));
    }

    /// The block state at a position of a generated chunk.
    #[must_use]
    pub fn block(&self, x: i32, y: i32, z: i32) -> &str {
        self.region.shared.registry.name(self.region.get(x, y, z))
    }

    /// The state at a position.
    #[must_use]
    pub fn state(&self, x: i32, y: i32, z: i32) -> State {
        self.region.get(x, y, z)
    }

    /// The registry.
    #[must_use]
    pub fn registry(&self) -> &StateRegistry {
        &self.region.shared.registry
    }

    /// Drops chunks that are no longer needed, keeping the 13 by 13 chunks around `(cx, cz)`.
    pub fn retain_near(&mut self, (cx, cz): (i32, i32)) {
        self.retain(|p| (p.0 - cx).abs() <= 6 && (p.1 - cz).abs() <= 6);
    }
}
