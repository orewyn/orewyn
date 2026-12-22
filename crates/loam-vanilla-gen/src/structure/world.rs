//! The structures of one world: which starts each chunk has, and which starts reach it.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use super::context::Context;
use super::data::{Adaptation, Catalog};
use super::generate::generate;
use super::geom::BBox;
use super::heights::Heights;
use super::jigsaw::Piece;
use super::placement::{Grid, PlacementQuery, large_feature_random};
use super::pool::Library;
use super::rings::ring_positions;
use crate::data::DataError;
use crate::random::RandomSource;
use crate::terrain::TerrainGenerator;

/// How far, in chunks, a start can reach (`createReferences`).
const REACH: i32 = 8;

/// Chunks whose starts are kept before the cache is dropped.
const CACHED_CHUNKS: usize = 8192;

/// One structure start.
#[derive(Debug)]
pub struct Start {
    /// Index into [`Catalog::sets`].
    pub set: usize,
    /// Index into [`Catalog::structures`].
    pub structure: usize,
    /// The chunk it starts in.
    pub chunk: (i32, i32),
    /// The jigsaw pieces.
    pub pieces: Vec<Piece>,
    /// The piece boxes of the other ported types (mineshafts); the rest have none yet.
    pub boxes: Vec<BBox>,
}

impl Start {
    /// The boxes of all pieces.
    pub fn piece_boxes(&self) -> impl Iterator<Item = BBox> + '_ {
        let jigsaw = self.pieces.iter().map(|p| p.bbox);
        jigsaw.chain(self.boxes.iter().copied())
    }

    /// `getBoundingBox`: around all pieces, grown by 12 where the terrain adapts; `None`
    /// without pieces.
    #[must_use]
    pub fn bounding_box(&self, catalog: &Catalog) -> Option<BBox> {
        let all = self.piece_boxes().reduce(BBox::union)?;
        let adapts = catalog.structures.get(self.structure)?.adaptation != Adaptation::None;
        Some(if adapts { all.inflated(12) } else { all })
    }
}

type Rings = Arc<[(i32, i32)]>;
type ChunkStarts = Rc<[Rc<Start>]>;

/// The structures of one seed. It is not shared between threads.
pub struct WorldStructures {
    catalog: Arc<Catalog>,
    library: Library,
    heights: Heights,
    rings: RefCell<BTreeMap<usize, Rings>>,
    starts: RefCell<BTreeMap<(i32, i32), ChunkStarts>>,
}

impl WorldStructures {
    /// The structures of the data in `catalog`.
    #[must_use]
    pub fn new(catalog: Arc<Catalog>) -> Self {
        Self {
            library: Library::new(catalog.root.clone()),
            catalog,
            heights: Heights::default(),
            rings: RefCell::default(),
            starts: RefCell::default(),
        }
    }

    /// The data.
    #[must_use]
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// The ring positions of set `set`, computed once; empty for other placements.
    #[must_use]
    pub fn rings(&self, terrain: &TerrainGenerator, set: usize) -> Rings {
        if let Some(r) = self.rings.borrow().get(&set) {
            return Arc::clone(r);
        }
        let found: Rings = match self.catalog.sets.get(set).map(|s| &s.placement.grid) {
            Some(Grid::Rings {
                distance,
                spread,
                count,
                preferred,
            }) => ring_positions(terrain, (*distance, *spread, *count), preferred).into(),
            _ => Arc::from([]),
        };
        self.rings.borrow_mut().insert(set, Arc::clone(&found));
        found
    }

    /// Whether the placement of set `set` proposes `chunk`, before biomes.
    #[must_use]
    pub fn is_structure_chunk(
        &self,
        terrain: &TerrainGenerator,
        set: usize,
        chunk: (i32, i32),
    ) -> bool {
        let rings = |s: usize| self.rings(terrain, s);
        PlacementQuery {
            catalog: &self.catalog,
            seed: terrain.seed(),
            rings: &rings,
        }
        .is_structure_chunk(set, chunk)
    }

    /// `tryGenerateStartInChunk`: the start of set `set` in `chunk`, drawing among its
    /// structures by weight until one can start.
    ///
    /// # Errors
    /// When the data is malformed.
    pub fn start(
        &self,
        terrain: &TerrainGenerator,
        set: usize,
        chunk: (i32, i32),
    ) -> Result<Option<Start>, DataError> {
        let Some(s) = self.catalog.sets.get(set) else {
            return Ok(None);
        };
        if !self.is_structure_chunk(terrain, set, chunk) {
            return Ok(None);
        }
        let mut options = s.structures.clone();
        let mut random = large_feature_random(terrain.seed(), chunk.0, chunk.1);
        let mut total: i32 = options.iter().map(|o| o.1).sum();
        while !options.is_empty() {
            let index = if s.structures.len() == 1 {
                0
            } else {
                let mut choice = random.next_int_bounded(total);
                options
                    .iter()
                    .position(|o| {
                        choice -= o.1;
                        choice < 0
                    })
                    .unwrap_or(0)
            };
            let (structure, weight) = options.remove(index);
            total -= weight;
            let Some(def) = self.catalog.structures.get(structure) else {
                continue;
            };
            let ctx = Context {
                terrain,
                heights: &self.heights,
                library: &self.library,
                biomes: &def.biomes,
            };
            if let Some(made) = generate(&ctx, def, chunk)? {
                return Ok(Some(Start {
                    set,
                    structure,
                    chunk,
                    pieces: made.pieces,
                    boxes: made.boxes,
                }));
            }
        }
        Ok(None)
    }

    /// The starts of every set in `chunk`.
    ///
    /// # Errors
    /// When the data is malformed.
    pub fn starts(
        &self,
        terrain: &TerrainGenerator,
        chunk: (i32, i32),
    ) -> Result<Rc<[Rc<Start>]>, DataError> {
        if let Some(found) = self.starts.borrow().get(&chunk) {
            return Ok(Rc::clone(found));
        }
        let mut out = Vec::new();
        for set in 0..self.catalog.sets.len() {
            if let Some(start) = self.start(terrain, set, chunk)? {
                out.push(Rc::new(start));
            }
        }
        let out: Rc<[Rc<Start>]> = out.into();
        let mut cache = self.starts.borrow_mut();
        if cache.len() >= CACHED_CHUNKS {
            cache.clear();
        }
        cache.insert(chunk, Rc::clone(&out));
        Ok(out)
    }

    /// The starts whose box reaches `chunk` (`createReferences`). Starts without pieces are
    /// not among them.
    ///
    /// # Errors
    /// When the data is malformed.
    pub fn references(
        &self,
        terrain: &TerrainGenerator,
        (cx, cz): (i32, i32),
    ) -> Result<Vec<Rc<Start>>, DataError> {
        let mut out = Vec::new();
        for x in cx - REACH..=cx + REACH {
            for z in cz - REACH..=cz + REACH {
                for start in self.starts(terrain, (x, z))?.iter() {
                    let reaches = start
                        .bounding_box(&self.catalog)
                        .is_some_and(|b| b.meets_chunk(cx, cz, 0));
                    if reaches {
                        out.push(Rc::clone(start));
                    }
                }
            }
        }
        Ok(out)
    }
}
