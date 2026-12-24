//! The batched service: a queue, a work limit per tick, pool jobs, a cache.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_shared::world::{BlockPos, ChunkPos};

use super::cache::{Entry, PathCache, key};
use super::{Path, PathRequest, PathWorld, Scratch, find_path};
use crate::kernel::{EntityId, Pool};

/// Requests taken at a time. A constant, so that which requests run in a
/// tick does not depend on the worker count.
const WAVE: usize = 64;

/// The queue is at its limit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("path queue is full, dropped the request of entity {0:?}")]
pub struct QueueFull(pub EntityId);

/// The answer to one request.
#[derive(Debug, Clone, PartialEq)]
pub struct PathOutcome {
    /// Who asked.
    pub entity: EntityId,
    /// The path, or none where vanilla returns none.
    pub path: Option<Arc<Path>>,
    /// Work spent: the nodes visited, or 1 for a cached answer.
    pub work: u32,
}

/// Pathfinding for one world.
#[derive(Debug)]
pub struct PathService {
    /// Waiting requests, oldest tick first, then by entity.
    queue: BTreeMap<(u64, EntityId), PathRequest>,
    /// The tick under which each waiting entity is queued.
    waiting: BTreeMap<EntityId, u64>,
    tick: u64,
    limit: usize,
    cache: PathCache,
    lanes: Vec<Scratch>,
}

impl PathService {
    /// A service with room for `queue` waiting requests and `cache` results.
    #[must_use]
    pub const fn new(queue: usize, cache: usize) -> Self {
        Self {
            queue: BTreeMap::new(),
            waiting: BTreeMap::new(),
            tick: 0,
            limit: queue,
            cache: PathCache::new(cache),
            lanes: Vec::new(),
        }
    }

    /// Queues a request. One already waiting for the entity is replaced and
    /// keeps its place.
    ///
    /// # Errors
    ///
    /// The queue is full.
    pub fn submit(&mut self, request: PathRequest) -> Result<(), QueueFull> {
        let entity = request.entity;
        let tick = match self.waiting.get(&entity) {
            Some(&tick) => tick,
            None if self.waiting.len() >= self.limit => return Err(QueueFull(entity)),
            None => self.tick,
        };
        self.waiting.insert(entity, tick);
        self.queue.insert((tick, entity), request);
        Ok(())
    }

    /// Drops the waiting request of an entity that is gone.
    pub fn cancel(&mut self, entity: EntityId) {
        if let Some(tick) = self.waiting.remove(&entity) {
            self.queue.remove(&(tick, entity));
        }
    }

    /// The number of waiting requests.
    #[must_use]
    pub fn pending(&self) -> usize {
        self.queue.len()
    }

    /// Tells the cache that the block at `pos` changed.
    pub fn invalidate(&mut self, pos: BlockPos) {
        self.cache.invalidate(pos);
    }

    /// Tells the cache that blocks of these chunk columns changed.
    pub fn invalidate_chunks(&mut self, chunks: &BTreeSet<ChunkPos>) {
        self.cache.invalidate_chunks(chunks);
    }

    /// Answers waiting requests, oldest first, until at least `budget` nodes
    /// are visited or none waits; the budget is passed by less than one
    /// search. The outcomes are in entity order.
    pub fn run<W: PathWorld + ?Sized>(
        &mut self,
        world: &W,
        pool: &Pool,
        budget: u64,
    ) -> Vec<PathOutcome> {
        let mut outcomes = Vec::new();
        let mut spent = 0;
        while spent < budget && !self.queue.is_empty() {
            spent += self.wave(world, pool, budget - spent, &mut outcomes);
        }
        self.tick += 1;
        outcomes.sort_unstable_by_key(|o| o.entity);
        outcomes
    }

    fn wave<W: PathWorld + ?Sized>(
        &mut self,
        world: &W,
        pool: &Pool,
        left: u64,
        out: &mut Vec<PathOutcome>,
    ) -> u64 {
        let mut misses = Vec::new();
        let mut spent = 0;
        // What the taken searches can visit at most, so that a tick passes its
        // budget by less than one search.
        let mut worst = 0;
        for _ in 0..WAVE {
            if worst >= left {
                break;
            }
            let Some(((_, entity), request)) = self.queue.pop_first() else {
                break;
            };
            self.waiting.remove(&entity);
            let key = key(&request);
            match self.cache.get(&key) {
                Some(hit) => {
                    spent += 1;
                    out.push(PathOutcome {
                        entity,
                        path: hit.path.clone(),
                        work: 1,
                    });
                }
                None => {
                    worst += request.mover.max_visited();
                    misses.push((key, request));
                }
            }
        }
        let found = self.search(world, pool, &misses);
        for ((key, request), (entry, work)) in misses.into_iter().zip(found) {
            spent += u64::from(work);
            out.push(PathOutcome {
                entity: request.entity,
                path: entry.path.clone(),
                work,
            });
            self.cache.insert(key, entry);
        }
        spent
    }

    /// Runs the searches as pool jobs; results come back in request order.
    fn search<W: PathWorld + ?Sized>(
        &mut self,
        world: &W,
        pool: &Pool,
        requests: &[(Vec<u64>, PathRequest)],
    ) -> Vec<(Entry, u32)> {
        // More lanes than workers, so that work stealing can even them out.
        let lanes = (pool.workers() * 4).min(requests.len());
        if self.lanes.len() < lanes {
            self.lanes.resize_with(lanes, Scratch::default);
        }
        let mut units: Vec<(usize, &mut Scratch)> =
            self.lanes.iter_mut().take(lanes).enumerate().collect();
        let done = pool.map(&mut units, |(first, scratch)| {
            let mine = requests.iter().enumerate().skip(*first).step_by(lanes);
            mine.map(|(i, (_, request))| {
                let path = find_path(world, request, scratch).map(Arc::new);
                let read = scratch.bounds;
                (i, Entry { path, read }, scratch.visited.max(1))
            })
            .collect::<Vec<_>>()
        });
        let mut all: Vec<_> = done.into_iter().flatten().collect();
        all.sort_unstable_by_key(|&(i, ..)| i);
        all.into_iter()
            .map(|(_, entry, work)| (entry, work))
            .collect()
    }
}
