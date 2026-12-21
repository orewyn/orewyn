//! `FeatureWorld`: terrain chunks and their decoration, for the parity check and for callers
//! that generate whole areas.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use super::decorate::Decorator;
use super::heightmap::HeightPredicates;
use super::library::Library;
use super::region::{ChunkData, HEIGHT, MIN_Y, Region, Shared};
use super::registry::{State, StateRegistry};
use super::tags::Tags;
use crate::data::{DataError, WorldgenData};
use crate::terrain::TerrainGenerator;

/// Terrain chunks and the decoration written into them.
pub struct FeatureWorld {
    terrain: TerrainGenerator,
    decorator: Decorator,
    region: Region,
    /// The distinct biomes of each generated chunk.
    biomes: BTreeMap<(i32, i32), Vec<Arc<str>>>,
    decorated: BTreeSet<(i32, i32)>,
}

impl FeatureWorld {
    /// A world of one seed over the extracted data in `vanilla_dir`.
    ///
    /// # Errors
    /// When the data is missing or malformed.
    pub fn new(vanilla_dir: &Path, seed: i64) -> Result<Self, DataError> {
        let registry = StateRegistry::load(vanilla_dir)?;
        let blocks = Tags::load(vanilla_dir, "block");
        let fluids = Tags::load(vanilla_dir, "fluid");
        let heights = HeightPredicates::new(&registry, &blocks);
        let shared = Arc::new(Shared {
            registry,
            blocks,
            fluids,
            heights,
        });
        let lib = Arc::new(Library::new(
            Arc::clone(&shared),
            WorldgenData::new(vanilla_dir),
        ));
        Ok(Self {
            terrain: TerrainGenerator::new(vanilla_dir, seed)?,
            decorator: Decorator::new(vanilla_dir, lib, seed)?,
            region: Region::new(shared, seed),
            biomes: BTreeMap::new(),
            decorated: BTreeSet::new(),
        })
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
        let buffer = self.terrain.generate(pos.0, pos.1)?;
        let biomes = Arc::new(self.terrain.chunk_biomes(pos.0, pos.1));
        let registry = &self.region.shared.registry;
        let mut states: Vec<State> = Vec::with_capacity(HEIGHT as usize * 256);
        let air = registry.default_state("minecraft:air").unwrap_or(0);
        for y in MIN_Y..MIN_Y + HEIGHT {
            for z in 0..16 {
                for x in 0..16 {
                    let block = buffer.get(pos.0 * 16 + x, y, pos.1 * 16 + z);
                    states.push(registry.parse(block.as_str()).unwrap_or(air));
                }
            }
        }
        self.biomes.insert(pos, biomes.distinct());
        self.region.insert(pos, ChunkData::new(states, biomes));
        Ok(())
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
        for dz in -1..=1 {
            for dx in -1..=1 {
                let pos = (cx + dx, cz + dz);
                if self.decorated.contains(&pos) {
                    continue;
                }
                let mut distinct: Vec<Arc<str>> = Vec::new();
                for oz in -1..=1 {
                    for ox in -1..=1 {
                        for b in &self.biomes[&(pos.0 + ox, pos.1 + oz)] {
                            if !distinct.iter().any(|d| **d == **b) {
                                distinct.push(Arc::clone(b));
                            }
                        }
                    }
                }
                // The terrain of the 3 by 3 chunks around `pos` must exist.
                for oz in -1..=1 {
                    for ox in -1..=1 {
                        self.ensure_terrain((pos.0 + ox, pos.1 + oz))?;
                    }
                }
                self.decorator.decorate(&mut self.region, pos, &distinct)?;
                self.decorated.insert(pos);
            }
        }
        Ok(())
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

    /// Drops chunks that are no longer needed, keeping the 7 by 7 chunks around `(cx, cz)`.
    pub fn retain_near(&mut self, (cx, cz): (i32, i32)) {
        self.region
            .retain(|p| (p.0 - cx).abs() <= 6 && (p.1 - cz).abs() <= 6);
        self.biomes
            .retain(|p, _| (p.0 - cx).abs() <= 6 && (p.1 - cz).abs() <= 6);
        self.decorated
            .retain(|p| (p.0 - cx).abs() <= 6 && (p.1 - cz).abs() <= 6);
    }
}
