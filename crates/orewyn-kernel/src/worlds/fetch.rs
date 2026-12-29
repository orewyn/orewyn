//! `host:blocks/read.fetch`, light and block entities: what a plugin reads of chunks beyond
//! blocks, biomes and heights ([ADR-0231](../../../../docs/adr/ADR-0231-plugins-fetch-unloaded-chunks.md)).

use std::sync::Arc;

use orewyn_contracts::contracts::Handle;
use orewyn_shared::world::poi::poi_types;
use orewyn_shared::world::{Chunk, ChunkPos};

use super::share::Limit;
use super::{
    Fetch, FindPoints, Job, NearestPoint, Op, PointSearch, PointsOp, Sender, Worlds, lock_err,
};

/// The most chunks that one plugin fetches in one tick.
const MAX_FETCH: usize = 64;

/// The most searches of one plugin in one tick.
const MAX_SEARCHES: usize = 4;

/// The farthest that a search reaches, in blocks: as far as vanilla looks for a portal.
const MAX_RADIUS: u32 = 128;

/// The largest answer of `block-entities`.
const MAX_ENTITY_BYTES: usize = 4 << 20;

impl Worlds {
    /// Asks for chunks to be brought to the reads at the end of the tick, and returns the
    /// number of the request.
    ///
    /// # Errors
    ///
    /// A handle that is no world, or more chunks than a plugin may fetch in one tick.
    pub fn fetch(
        &self,
        by: &Sender<'_>,
        world: Handle,
        columns: Vec<[i32; 2]>,
    ) -> Result<u64, String> {
        let world = self.known(world)?;
        let ticket = self.reply_ticket(by)?;
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let (fetched, _) = q.share.used(by.plugin, Limit::Fetch);
        if fetched + columns.len() > MAX_FETCH {
            return Err(format!(
                "a plugin fetches at most {MAX_FETCH} chunks in one tick; {fetched} so far and {} more asked",
                columns.len()
            ));
        }
        q.share.record(by.plugin, Limit::Fetch, columns.len(), 0);
        let fetch = Fetch {
            world,
            columns,
            plugin: by.plugin.to_owned(),
            ticket,
        };
        Self::push_locked(&mut q, by, Op::Fetch(fetch));
        Ok(ticket)
    }

    /// Asks for the points of interest of `kind` near `center`, and returns the number of
    /// the request.
    ///
    /// # Errors
    ///
    /// A handle that is no world, a kind that is no point of interest, a radius over 128, or
    /// more searches than a plugin may make in one tick.
    pub fn find_points(
        &self,
        by: &Sender<'_>,
        world: Handle,
        center: [i32; 3],
        radius: u32,
        kind: &str,
    ) -> Result<u64, String> {
        let world = self.known(world)?;
        let wanted = poi_types(kind, &self.poi_tags())
            .ok_or_else(|| format!("no point of interest `{kind}`"))?;
        let radius = i32::try_from(radius.min(MAX_RADIUS + 1))
            .ok()
            .filter(|r| r.unsigned_abs() <= MAX_RADIUS)
            .ok_or_else(|| format!("a search reaches at most {MAX_RADIUS} blocks"))?;
        let ticket = self.reply_ticket(by)?;
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        let (searched, _) = q.share.used(by.plugin, Limit::Searches);
        if searched >= MAX_SEARCHES {
            return Err(format!(
                "a plugin searches at most {MAX_SEARCHES} times in one tick"
            ));
        }
        q.share.record(by.plugin, Limit::Searches, 1, 0);
        let search = FindPoints {
            world,
            center,
            radius,
            wanted,
            plugin: by.plugin.to_owned(),
            ticket,
        };
        Self::push_locked(&mut q, by, Op::Points(PointsOp::Find(search)));
        Ok(ticket)
    }

    /// Asks for the point of interest of `kind` nearest to `center`, and returns the number of
    /// the request. At the end of the tick `then` gets the search, which reads the stored
    /// chunks and so runs beside the tick.
    ///
    /// # Errors
    ///
    /// A handle that is no world, a kind that is no point of interest, or more searches open
    /// than [`Job::Search`] allows.
    pub fn locate_point(
        &self,
        by: &Sender<'_>,
        world: Handle,
        center: [i32; 3],
        kind: &str,
        then: impl FnOnce(u64, PointSearch) + Send + 'static,
    ) -> Result<u64, String> {
        let world = self.known(world)?;
        let wanted = poi_types(kind, &self.poi_tags())
            .ok_or_else(|| format!("no point of interest `{kind}`"))?;
        let ticket = self.open_job(by, Job::Search)?;
        let search = NearestPoint {
            world,
            center,
            wanted,
            ticket,
            then: Box::new(then),
        };
        let mut q = self.queue.lock().map_err(|_| lock_err())?;
        Self::push_locked(&mut q, by, Op::Points(PointsOp::Nearest(search)));
        Ok(ticket)
    }

    /// Lets the reads see these chunks until [`Worlds::drop_fetched`].
    pub(crate) fn publish_fetched(&self, world: &str, chunks: impl Iterator<Item = Arc<Chunk>>) {
        if let Ok(mut all) = self.fetched.write() {
            all.entry(world.to_owned())
                .or_default()
                .extend(chunks.map(|c| (c.pos, c)));
        }
    }

    /// Forgets the fetched chunks: their tick is over.
    pub(crate) fn drop_fetched(&self) {
        // Only a change unshares the table: a view then stays the newest.
        if let Ok(mut all) = self.fetched.write()
            && !all.is_empty()
        {
            all.clear();
        }
    }

    /// Sky and block light at each position, `None` where the chunk cannot be read or a layer
    /// is not lit.
    #[must_use]
    pub fn light_at(&self, world: &str, at: &[[i32; 3]]) -> Vec<[Option<u8>; 2]> {
        at.iter()
            .map(|&[x, y, z]| {
                let pos = ChunkPos::of_block(x, z);
                self.with_chunk(world, pos, |c| {
                    Some([true, false].map(|sky| c.light_at(sky, x, y, z)))
                })
                .unwrap_or_default()
            })
            .collect()
    }

    /// The block entities of these chunks, packed as `host:blocks/read.block-entities`
    /// answers them.
    ///
    /// # Errors
    ///
    /// When the answer would pass 4 MiB.
    pub fn block_entities_in(&self, world: &str, columns: &[[i32; 2]]) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        for &[x, z] in columns {
            self.with_chunk(world, ChunkPos { x, z }, |c| {
                for e in c.block_entities.values() {
                    for v in [e.pos.x, e.pos.y, e.pos.z] {
                        out.extend_from_slice(&v.to_le_bytes());
                    }
                    let len = u32::try_from(e.nbt.len()).ok()?;
                    out.extend_from_slice(&len.to_le_bytes());
                    out.extend_from_slice(&e.nbt);
                    if out.len() > MAX_ENTITY_BYTES {
                        break;
                    }
                }
                Some(())
            });
            if out.len() > MAX_ENTITY_BYTES {
                return Err("over 4 MiB of block entities; ask for fewer chunks".to_owned());
            }
        }
        Ok(out)
    }
}
