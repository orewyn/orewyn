//! The index of points of interest ([ADR-0278](../../../../docs/adr/ADR-0278-one-index-of-points-of-interest.md)):
//! the points of each chunk in memory are those of its blocks, with the claims that the chunk
//! holds; those of the other chunks are read from storage.

use crate::model::world_storage::WorldStorage;
use std::sync::Arc;

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::poi::{Occupancy, PoiType, Point, points_in};
use orewyn_shared::world::provider::Found;
use orewyn_shared::world::{BlockPos, BlockRegistry, ChunkPos, Status};

use super::entry::Entry;
use super::packed::Held;
use super::world::WorldChunks;

/// A search of which the chunks in memory are done. [`Survey::finish`] reads the others, and
/// may run on another thread.
pub(crate) struct Survey {
    found: Vec<Point>,
    stored: Vec<ChunkPos>,
    /// The chunks that are held packed: those of `stored` that are read from there.
    held: Held,
    storage: Option<Arc<dyn WorldStorage>>,
    registry: Arc<BlockRegistry>,
    world: String,
    wanted: Vec<&'static PoiType>,
    center: Pos,
    radius: i32,
}

impl WorldChunks {
    /// The points of the types `wanted` within `radius` blocks of `center` on x and z, at any
    /// height, in the chunks that are in memory. They come chunk by chunk (z, then x), lowest first
    /// in each.
    #[must_use]
    pub fn points_within(
        &self,
        center: Pos,
        radius: i32,
        wanted: &[&'static PoiType],
        occupancy: Occupancy,
    ) -> Vec<Point> {
        let Some(registry) = self.registry() else {
            return Vec::new();
        };
        let mut found: Vec<Point> = Vec::new();
        for pos in chunks_around(center, radius) {
            found.extend(self.points_of(pos, registry).into_iter().flatten());
        }
        found.retain(|p| wanted.contains(&p.kind) && inside(p, center, radius));
        found.retain(|p| occupancy.accepts(p));
        found
    }

    /// Takes one ticket of the point at `pos`, at once. `false` if none is free, or there is
    /// no point in a chunk at `full`.
    pub fn claim_point(&mut self, pos: Pos) -> bool {
        self.change_tickets(pos, 1)
    }

    /// Gives one ticket of the point at `pos` back. `false` if all are free, or there is no
    /// point in a chunk at `full`.
    pub fn release_point(&mut self, pos: Pos) -> bool {
        self.change_tickets(pos, -1)
    }

    fn change_tickets(&mut self, [x, y, z]: Pos, by: i32) -> bool {
        let at = ChunkPos::of_block(x, z);
        let Some(registry) = self.registry_arc() else {
            return false;
        };
        let point = self
            .points_of(at, &registry)
            .and_then(|points| points.iter().find(|p| p.pos == [x, y, z].into()).copied());
        let Some(point) = point else {
            return false;
        };
        let max = point.kind.max_tickets;
        let taken = max - point.free_tickets + by;
        if !(0..=max).contains(&taken) {
            return false;
        }
        let Some(entry) = self.entries.get_mut(&at) else {
            return false;
        };
        let Some(chunk) = entry.edit() else {
            return false;
        };
        let claims = &mut chunk.claims;
        if taken == 0 {
            claims.remove(&BlockPos { x, y, z });
        } else {
            claims.insert(BlockPos { x, y, z }, taken);
        }
        entry.points.take();
        true
    }

    /// The indexed points of a chunk at `full`.
    pub(super) fn points_of(&self, pos: ChunkPos, registry: &BlockRegistry) -> Option<&[Point]> {
        let entry: &Entry = self.entries.get(&pos)?;
        let chunk = entry.chunk.as_ref().filter(|c| c.status == Status::Full)?;
        Some(
            entry
                .points
                .get_or_init(|| points_in(chunk, registry, |_| true)),
        )
    }

    /// Looks for the points of the types `wanted` within `radius` blocks of `center` on x and
    /// z, at any height, in the whole world.
    pub(crate) fn survey(
        &self,
        center: Pos,
        radius: i32,
        wanted: Vec<&'static PoiType>,
    ) -> Option<Survey> {
        let registry = self.registry_arc()?;
        let mut found = Vec::new();
        let mut stored = Vec::new();
        for pos in chunks_around(center, radius) {
            match self.entries.get(&pos).and_then(|e| e.chunk.as_ref()) {
                Some(chunk) => match self.points_of(pos, &registry) {
                    Some(points) => found.extend_from_slice(points),
                    None => found.extend(points_in(chunk, &registry, |_| true)),
                },
                None => stored.push(pos),
            }
        }
        let held = self.away.held.clone();
        Some(Survey {
            found,
            stored,
            held,
            storage: self.providers.storage.clone(),
            registry,
            world: self.ctx.world.clone(),
            wanted,
            center,
            radius,
        })
    }
}

/// How far `/locate poi` and `locate-point` look, in blocks.
pub(crate) const LOCATE_REACH: i32 = 256;

/// The chunks that the square of `radius` blocks around `center` touches, by z, then x.
fn chunks_around([x, _, z]: Pos, radius: i32) -> impl Iterator<Item = ChunkPos> {
    let low = ChunkPos::of_block(x.saturating_sub(radius), z.saturating_sub(radius));
    let high = ChunkPos::of_block(x.saturating_add(radius), z.saturating_add(radius));
    (low.z..=high.z).flat_map(move |z| (low.x..=high.x).map(move |x| ChunkPos { x, z }))
}

/// Whether a point is within `radius` blocks of `center` on both x and z.
fn inside(point: &Point, [x, _, z]: Pos, radius: i32) -> bool {
    let radius = radius.unsigned_abs();
    point.pos.x.abs_diff(x) <= radius && point.pos.z.abs_diff(z) <= radius
}

impl Survey {
    /// The point nearest to the centre in a straight line, within the reach of the survey, as
    /// `/locate poi` finds it.
    ///
    /// # Errors
    ///
    /// As [`Self::finish`].
    pub(crate) fn nearest(self) -> Result<Option<Found>, String> {
        let (from, reach) = (self.center, i64::from(self.radius));
        let points = self.finish()?;
        let distance = |p: &Point| -> i64 {
            let gaps = <Pos>::from(p.pos).into_iter().zip(from);
            gaps.map(|(a, b)| i64::from(a.abs_diff(b)).pow(2)).sum()
        };
        let near = points.iter().filter(|p| distance(p) <= reach.pow(2));
        Ok(near.min_by_key(|p| distance(p)).map(|p| Found {
            id: p.kind.id.to_owned(),
            at: p.pos,
        }))
    }

    /// Every point of the search.
    ///
    /// # Errors
    ///
    /// Returns the message of the storage if a chunk cannot be read.
    pub(crate) fn finish(self) -> Result<Vec<Point>, String> {
        let Self {
            mut found,
            mut stored,
            held,
            storage,
            registry,
            world,
            wanted,
            center,
            radius,
        } = self;
        let mut failed = None;
        stored.retain(|pos| match held.get(pos).map(|c| c.unpack()) {
            Some(Ok(chunk)) => {
                if chunk.status == Status::Full {
                    found.extend(points_in(&chunk, &registry, |_| true));
                }
                false
            }
            Some(Err(why)) => {
                failed = Some(why);
                false
            }
            None => true,
        });
        if let Some(why) = failed {
            return Err(why);
        }
        if let Some(storage) = storage.filter(|_| !stored.is_empty()) {
            if let Some(points) = storage.points_of_interest(&world, &stored) {
                found.extend(points?);
            } else {
                let loaded = storage.load(&world, &stored)?;
                let chunks = loaded.iter().flatten();
                found.extend(chunks.flat_map(|c| points_in(c, &registry, |_| true)));
            }
        }
        found.retain(|p| wanted.contains(&p.kind) && inside(p, center, radius));
        Ok(found)
    }
}
