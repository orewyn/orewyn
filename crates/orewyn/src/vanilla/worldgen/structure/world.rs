//! The structures of one world: which starts each chunk has, and which starts reach it.

use std::cell::{OnceCell, RefCell};
use std::collections::BTreeMap;
use std::rc::Rc;
use std::sync::Arc;

use super::data::{Adaptation, Catalog};
use super::geom::BBox;
use super::heights::Heights;
use super::library::Library;
use super::piece::{AfterPlace, StructurePiece};
use super::placement::{Grid, PlacementQuery};
use super::rings::Rings;
use crate::vanilla::worldgen::biome::BiomeFilter;
use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::terrain::TerrainGenerator;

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
    /// The pieces, in vanilla's order; the types not ported yet have none.
    pub pieces: Vec<Rc<dyn StructurePiece>>,
    /// What the structure does once its pieces are placed in a chunk.
    pub after_place: Option<Rc<dyn AfterPlace>>,
    /// The box as the start was made: vanilla keeps it though pieces may move later.
    pub(super) bounds: OnceCell<Option<BBox>>,
}

impl Start {
    /// The boxes of all pieces.
    pub fn piece_boxes(&self) -> impl Iterator<Item = BBox> + '_ {
        self.pieces.iter().map(|p| p.bounding_box())
    }

    /// `getBoundingBox`: around all pieces, grown by 12 where the terrain adapts; `None`
    /// without pieces.
    #[must_use]
    pub fn bounding_box(&self, catalog: &Catalog) -> Option<BBox> {
        *self.bounds.get_or_init(|| {
            let all = self.piece_boxes().reduce(BBox::union)?;
            let adapts = catalog.structures.get(self.structure)?.adaptation != Adaptation::None;
            Some(if adapts { all.inflated(12) } else { all })
        })
    }
}

type ChunkStarts = Rc<[Rc<Start>]>;

/// The structures of one seed. It is not shared between threads.
pub struct WorldStructures {
    pub(super) catalog: Arc<Catalog>,
    pub(super) library: Library,
    pub(super) heights: Heights,
    pub(super) filters: RefCell<BTreeMap<usize, Rc<BiomeFilter>>>,
    rings: RefCell<BTreeMap<usize, Option<Rc<Rings>>>>,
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
            filters: RefCell::default(),
            rings: RefCell::default(),
            starts: RefCell::default(),
        }
    }

    /// The data.
    #[must_use]
    pub fn catalog(&self) -> &Catalog {
        &self.catalog
    }

    /// The ring positions of set `set`, made once; `None` for other placements.
    #[must_use]
    pub fn rings(&self, terrain: &TerrainGenerator, set: usize) -> Option<Rc<Rings>> {
        if let Some(r) = self.rings.borrow().get(&set) {
            return r.clone();
        }
        let made = match self.catalog.sets.get(set).map(|s| &s.placement.grid) {
            Some(Grid::Rings {
                distance,
                spread,
                count,
                preferred,
            }) => {
                let shape = (*distance, *spread, *count);
                Some(Rc::new(Rings::new(terrain.ring_seed(), shape, preferred)))
            }
            _ => None,
        };
        self.rings.borrow_mut().insert(set, made.clone());
        made
    }

    /// Whether the placement of set `set` proposes `chunk`, before biomes.
    #[must_use]
    pub fn is_structure_chunk(
        &self,
        terrain: &TerrainGenerator,
        set: usize,
        chunk: (i32, i32),
    ) -> bool {
        let on_ring =
            |s: usize, at: (i32, i32)| self.rings(terrain, s).is_some_and(|r| r.holds(terrain, at));
        PlacementQuery {
            catalog: &self.catalog,
            seed: terrain.seed(),
            on_ring: &on_ring,
        }
        .is_structure_chunk(set, chunk)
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
