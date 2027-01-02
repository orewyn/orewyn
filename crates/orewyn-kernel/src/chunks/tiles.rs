//! The order of the steps that write the chunks around their own
//! ([ADR-0739](../../../../docs/adr/ADR-0739-writing-steps-run-in-tiles.md)). The chunks that
//! one request adds are cut into tiles of 2 by 2, and the tiles take the step in four turns.
//! Tiles of one turn do not overlap, so they run at the same time.

use std::collections::BTreeSet;
use std::sync::Arc;

use orewyn_shared::world::{Chunk, ChunkPos, Status, Step};

use super::entry::Entry;
use super::plan;
use super::world::WorldChunks;
use super::writes::square;

/// The chunks on a side of a tile.
const SIDE: u32 = 2;

/// Where a chunk stands in the order of the writing steps: overlapping steps run from the lowest
/// to the highest, and the chunks of one tile in x then z order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Place {
    /// The request that first wanted the chunk at the step. A later one is higher, so it never
    /// changes what the chunks before it wait for.
    request: u64,
    /// The turn of the tile, 0 to 3.
    turn: u32,
    /// The column and the row of the tile in its request.
    tile: (u32, u32),
}

/// The chunks that take a writing step in one job.
pub(super) struct Tile {
    /// In the order in which they take the step.
    pub centres: Vec<ChunkPos>,
    /// Every other chunk that the step reads, by its offset from the first centre.
    pub nbrs: Vec<(i8, i8, Arc<Chunk>)>,
}

impl WorldChunks {
    /// The step that writes its neighbours, if the plan has one.
    // ponytail: a plan with two such steps orders both by the first one. Upgrade path: a place
    // for each step.
    pub(super) fn writing(&self) -> Option<Step> {
        let plan = self.pipeline.plan.as_ref()?;
        plan.steps().iter().copied().find(|s| s.writes)
    }

    /// Gives the chunks of one request that take the writing step their places. The tiles follow
    /// from the request alone, and not from what is in memory or made already, which depends on
    /// the timing of the threads.
    pub(super) fn place(&mut self, needed: impl IntoIterator<Item = (ChunkPos, Status)>) {
        let Some(step) = self.writing() else {
            return;
        };
        let takes: Vec<ChunkPos> = (needed.into_iter())
            .filter(|(_, wanted)| *wanted >= step.status)
            .map(|(pos, _)| pos)
            .collect();
        let west = takes.iter().map(|p| p.x).min().unwrap_or(0);
        let north = takes.iter().map(|p| p.z).min().unwrap_or(0);
        self.place_from(ChunkPos { x: west, z: north }, takes);
    }

    /// [`Self::place`] for the chunks `takes` of a request whose north west corner is `corner`.
    /// The corner is that of all the request wants at the writing step, also of chunks that it
    /// leaves out of `takes` as they have a place.
    pub(super) fn place_from(&mut self, corner: ChunkPos, takes: Vec<ChunkPos>) {
        self.kept.requests += 1;
        for pos in takes {
            let tile = (
                pos.x.abs_diff(corner.x) / SIDE,
                pos.z.abs_diff(corner.z) / SIDE,
            );
            let place = Place {
                request: self.kept.requests,
                turn: tile.0 % 2 * 2 + tile.1 % 2,
                tile,
            };
            if let Some(e) = self.entries.get_mut(&pos) {
                e.place.get_or_insert(place);
            }
        }
    }

    /// [`Self::place`] for a request of these chunks at `full`.
    pub(super) fn place_around(&mut self, chunks: &[ChunkPos]) {
        let needed = plan::required(&self.pipeline, chunks.iter().copied());
        self.place(needed);
    }

    /// Takes the place of a chunk that no request wants at the writing step any more, so that
    /// the next request gives it one.
    pub(super) fn displace(&mut self, pos: ChunkPos) {
        let step = self.writing();
        if let Some(e) = self.entries.get_mut(&pos)
            && e.wants.status() < step.map(|s| s.status)
        {
            e.place = None;
        }
    }

    /// The entry at `pos`, if it still has to take `step`.
    pub(super) fn untaken(&self, pos: ChunkPos, step: Step) -> Option<&Entry> {
        self.entries.get(&pos).filter(|e| {
            let wanted = e.wants.status().is_some_and(|w| w >= step.status);
            let below = e.chunk.as_ref().is_none_or(|c| c.status < step.status);
            !e.failed && wanted && below
        })
    }

    /// The chunks of the tile of `pos` that still have to take `step`, if `pos` is the first. A
    /// chunk whose step failed goes alone, so that it holds back only those after it.
    fn centres(&self, pos: ChunkPos, step: Step) -> Option<(Place, Vec<ChunkPos>)> {
        let place = self.untaken(pos, step)?.place?;
        let mut failures = 0;
        let mut centres = Vec::new();
        for at in square(pos, 1) {
            if let Some(e) = self.untaken(at, step).filter(|e| e.place == Some(place)) {
                failures += e.failures;
                centres.push(at);
            }
        }
        if centres.first() != Some(&pos) {
            return None;
        }
        if failures > 0 {
            centres.truncate(1);
        }
        Some((place, centres))
    }

    /// The tile that starts at `pos`, if it can take `step` now: the chunks around it are there,
    /// and no chunk before it whose writes overlap has still to take the step.
    pub(super) fn tile(&self, pos: ChunkPos, step: Step) -> Option<Tile> {
        let (place, centres) = self.centres(pos, step)?;
        let radius = i32::from(step.radius);
        // Most tiles lack a chunk around them. That is found first, before anything that
        // costs more or allocates.
        let there = |at: ChunkPos| {
            let chunk = self.entries.get(&at).and_then(|e| e.chunk.as_ref());
            at == pos || chunk.is_some_and(|c| c.status >= step.needs)
        };
        if !centres.iter().all(|c| square(*c, radius).all(there)) {
            return None;
        }
        let waits = |centre: &ChunkPos| {
            square(*centre, 2 * radius).any(|other| {
                let before = self.untaken(other, step).and_then(|e| e.place);
                before.is_some_and(|p| p < place)
            })
        };
        if centres.iter().any(waits) {
            return None;
        }
        let region: BTreeSet<ChunkPos> = centres.iter().flat_map(|c| square(*c, radius)).collect();
        let mut nbrs = Vec::new();
        for at in region.into_iter().filter(|at| *at != pos) {
            let chunk = self.entries.get(&at)?.chunk.as_ref()?;
            let (dx, dz) = (at.x.checked_sub(pos.x)?, at.z.checked_sub(pos.z)?);
            nbrs.push((dx.try_into().ok()?, dz.try_into().ok()?, Arc::clone(chunk)));
        }
        Some(Tile { centres, nbrs })
    }
}
