//! Results of earlier searches, for the same mob state asking again.
//!
//! The key holds everything about the request that can change the result, so
//! a hit is exactly what a new search would give as long as no block that the
//! search read has changed: [`PathCache::invalidate`] drops those entries.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use orewyn_shared::world::{BlockPos, ChunkPos};

use super::{Path, PathRequest};

/// Everything of a request except who asks.
pub(super) fn key(request: &PathRequest) -> Vec<u64> {
    let m = &request.mover;
    let flags = [
        m.on_ground,
        m.in_water,
        m.can_float,
        m.can_pass_doors,
        m.can_open_doors,
        m.can_walk_over_fences,
        m.can_walk_on_lava,
        m.can_breach,
    ];
    let mut key = Vec::with_capacity(40 + request.targets.len() * 2);
    key.extend(m.pos.map(f64::to_bits));
    key.extend([
        m.mode as u64,
        u64::from(m.width.to_bits()),
        u64::from(m.height.to_bits()),
        u64::from(m.step_height.to_bits()),
        u64::from(m.follow_range.to_bits()),
        u64::from(m.visit_factor.to_bits()),
        u64::from(m.max_fall.cast_unsigned()),
        u64::from(request.reach.cast_unsigned()),
        flags.iter().fold(0, |bits, &f| bits << 1 | u64::from(f)),
        m.seed,
    ]);
    key.extend(m.malus.bits());
    for t in &request.targets {
        key.push(super::table::pack(*t));
    }
    key
}

/// A cached answer and the box of blocks it depends on.
#[derive(Debug, Clone)]
pub(super) struct Entry {
    pub path: Option<Arc<Path>>,
    pub read: Option<(BlockPos, BlockPos)>,
}

/// A bounded map, dropping the oldest entry when full.
#[derive(Debug)]
pub(super) struct PathCache {
    entries: BTreeMap<Vec<u64>, Entry>,
    order: VecDeque<Vec<u64>>,
    capacity: usize,
}

impl PathCache {
    pub(super) const fn new(capacity: usize) -> Self {
        Self {
            entries: BTreeMap::new(),
            order: VecDeque::new(),
            capacity,
        }
    }

    pub(super) fn get(&self, key: &[u64]) -> Option<&Entry> {
        self.entries.get(key)
    }

    pub(super) fn insert(&mut self, key: Vec<u64>, entry: Entry) {
        if self.capacity == 0 || self.entries.contains_key(&key) {
            return;
        }
        if self.entries.len() >= self.capacity
            && let Some(oldest) = self.order.pop_front()
        {
            self.entries.remove(&oldest);
        }
        self.order.push_back(key.clone());
        self.entries.insert(key, entry);
    }

    /// Drops every entry whose search read the box around `pos`.
    ///
    /// `ponytail:` a scan of all entries for each changed block; index them
    /// by chunk section when block changes and the cache meet in a profile.
    pub(super) fn invalidate(&mut self, pos: BlockPos) {
        self.entries.retain(|_, e| {
            e.read.is_none_or(|(min, max)| {
                let inside = |v, lo, hi| (lo..=hi).contains(&v);
                !(inside(pos.x, min.x, max.x)
                    && inside(pos.y, min.y, max.y)
                    && inside(pos.z, min.z, max.z))
            })
        });
        let entries = &self.entries;
        self.order.retain(|k| entries.contains_key(k));
    }

    /// Drops every entry whose search read one of these chunk columns.
    pub(super) fn invalidate_chunks(&mut self, chunks: &BTreeSet<ChunkPos>) {
        if self.entries.is_empty() || chunks.is_empty() {
            return;
        }
        self.entries.retain(|_, e| {
            e.read.is_none_or(|(min, max)| {
                let low = ChunkPos::of_block(min.x, min.z);
                let high = ChunkPos::of_block(max.x, max.z);
                !chunks
                    .iter()
                    .any(|c| (low.x..=high.x).contains(&c.x) && (low.z..=high.z).contains(&c.z))
            })
        });
        let entries = &self.entries;
        self.order.retain(|k| entries.contains_key(k));
    }
}
