//! The kernel's side: which worlds load chunks, and the tick step that moves them.

use std::collections::BTreeMap;

use loam_world::ChunkPos;
use loam_world::provider::WorldCtx;

use super::world::{Providers, Settings, WorldChunks};
use crate::tick::State;

/// A world that loads chunks: its providers, seed and settings.
pub struct ChunkWorld {
    /// The providers of the world.
    pub providers: Providers,
    /// The seed, after storage and config have agreed on it.
    pub seed: i64,
    /// Whether the world has structures.
    pub structures: bool,
    /// How chunks load.
    pub settings: Settings,
}

/// The chunk managers of the worlds that load chunks. The block states of the first world go to
/// `known`, for the names that plugins use.
pub(crate) fn build(
    worlds: BTreeMap<String, ChunkWorld>,
    known: &crate::worlds::Worlds,
) -> BTreeMap<String, WorldChunks> {
    if let Some(r) = worlds.values().find_map(|w| w.settings.blocks.clone()) {
        known.set_block_registry(r);
    }
    worlds
        .into_iter()
        .map(|(id, w)| {
            let ctx = WorldCtx {
                world: id.clone(),
                seed: w.seed,
                structures: w.structures,
            };
            (id, WorldChunks::new(ctx, w.providers, w.settings))
        })
        .collect()
}

/// The chunk that a position is in.
#[allow(
    clippy::cast_possible_truncation,
    reason = "clamped to the range of a block position first"
)]
pub(super) fn chunk_of(x: f64, z: f64) -> ChunkPos {
    let block = |v: f64| v.floor().clamp(-30_000_000.0, 30_000_000.0) as i32;
    ChunkPos::of_block(block(x), block(z))
}

impl State {
    /// Moves the chunks of each world forward, with the players' chunks as tickets.
    pub(crate) fn tick_chunks(&mut self) {
        let mut viewers: BTreeMap<&str, Vec<ChunkPos>> = BTreeMap::new();
        for (entity, world) in &self.members {
            if let Some(p) = self.parts.positions.get(entity) {
                viewers
                    .entry(world.as_str())
                    .or_default()
                    .push(chunk_of(p.x, p.z));
            }
        }
        for (id, chunks) in &mut self.chunks {
            let mut at = viewers.remove(id.as_str()).unwrap_or_default();
            at.sort();
            let report = chunks.tick(&self.pool, &at);
            if !report.ready.is_empty() || !report.unloaded.is_empty() {
                self.worlds.publish_chunks(id, chunks.full_chunks());
                tracing::debug!(world = %id, ready = report.ready.len(), unloaded = report.unloaded.len(), "chunks changed");
            }
        }
    }

    /// Saves every changed chunk, at shutdown.
    pub(crate) fn flush_chunks(&mut self) {
        for (id, chunks) in &mut self.chunks {
            let took = chunks.flush(&self.pool);
            if !chunks.is_empty() {
                tracing::info!(world = %id, ?took, "chunks saved");
            }
        }
    }
}
