//! The kernel's side: which worlds load chunks, and the tick step that moves them.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::Preset;
use orewyn_shared::world::behaviour::BlockView as _;
use orewyn_shared::world::game_rules::SPECTATORS_GENERATE_CHUNKS;
use orewyn_shared::world::provider::WorldCtx;

use super::Providers;
use super::settings::Settings;
use super::world::{Report, WorldChunks};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::kernel::world_events;
use crate::model::GameMode;

/// What changed in a tick, by world.
pub(crate) type Reports = BTreeMap<String, Report>;

/// A world that loads chunks: its providers, seed and settings.
pub struct ChunkWorld {
    /// The providers of the world.
    pub providers: Providers,
    /// The seed, after storage and config have agreed on it.
    pub seed: i64,
    /// Whether the world has structures.
    pub structures: bool,
    /// The overworld preset, after storage and config have agreed on it.
    pub preset: Preset,
    /// How chunks load.
    pub settings: Settings,
    /// Where the portals of the world lead.
    pub portals: crate::kernel::portals::Links,
}

/// The chunk managers of the worlds that load chunks. The block states of the first world go to
/// `known`, for the names that plugins use.
pub(crate) fn build(
    worlds: BTreeMap<String, ChunkWorld>,
    known: &crate::kernel::worlds::Worlds,
) -> BTreeMap<String, WorldChunks> {
    if let Some(r) = worlds.values().find_map(|w| w.settings.blocks.clone()) {
        known.set_block_registry(r);
    }
    let writable = worlds
        .iter()
        .filter(|(_, w)| w.providers.storage.is_some() && !w.settings.read_only)
        .map(|(id, _)| id.clone());
    known.set_writable(writable.collect());
    worlds
        .into_iter()
        .map(|(id, w)| {
            let ctx = WorldCtx {
                world: id.clone(),
                seed: w.seed,
                structures: w.structures,
                dimension: w.settings.dimension_type.clone(),
                preset: w.preset,
            };
            let mut chunks = WorldChunks::new(ctx, w.providers, w.settings);
            chunks.link(w.portals);
            if let Some(searchable) = chunks.searchable() {
                known.publish_generator(searchable);
            }
            (id, chunks)
        })
        .collect()
}

impl WorldChunks {
    /// The generator of this world with what it is asked with; `None` without a generator.
    pub(crate) fn searchable(&self) -> Option<crate::kernel::worlds::Searchable> {
        let generator = Arc::clone(self.providers.generator.as_ref()?);
        let ctx = self.ctx.clone();
        Some(crate::kernel::worlds::Searchable { generator, ctx })
    }
}

/// The chunk that a position is in.
#[allow(
    clippy::cast_possible_truncation,
    reason = "clamped to the range of a block position first"
)]
pub(crate) fn chunk_of(x: f64, z: f64) -> ChunkPos {
    let block = |v: f64| v.floor().clamp(-30_000_000.0, 30_000_000.0) as i32;
    ChunkPos::of_block(block(x), block(z))
}

impl State {
    /// Moves the chunks of each world forward, with the players' chunks as tickets, and returns
    /// what changed in each world where something did.
    pub(crate) fn tick_chunks(&mut self) -> Reports {
        let mut reports = Reports::new();
        if self.chunks.is_empty() {
            return reports;
        }
        // The tick takes in what is finished.
        self.pool.wake().lower();
        let mut viewers = self.viewer_chunks();
        let mut radii = self.viewer_radii();
        let mut jobs = Vec::new();
        let ids: Vec<String> = self.chunks.keys().cloned().collect();
        for id in &ids {
            let at = viewers.remove(id).unwrap_or_default();
            // Before the chunks move: one that is pinned must not be among those that leave.
            self.settle_points(id);
            self.hold_stray_entities(id);
            let Some(chunks) = self.chunks.get_mut(id) else {
                continue;
            };
            let radii = radii.remove(id).unwrap_or_default();
            let (mut report, gone) = chunks.advance_tick(&self.pool, &at, radii);
            let saves = chunks.saves_now();
            self.take_up_entities(id);
            if saves {
                self.stow_entities(id);
            } else if !gone.is_empty() {
                self.stow_leaving(id, &gone);
            }
            let Some(chunks) = self.chunks.get_mut(id) else {
                continue;
            };
            chunks.unload_and_save(&self.pool, gone, &mut report);
            self.drop_stored_entities(id, &report.unloaded);
            let Some(chunks) = self.chunks.get(id) else {
                continue;
            };
            if self.tap.is_some() && !chunks.flights.log.is_empty() {
                jobs.push((id.clone(), chunks.flights.log.clone()));
            }
            if !report.ready.is_empty() || !report.unloaded.is_empty() {
                let ready = report.ready.iter().filter_map(|p| chunks.full(*p));
                self.worlds.publish_chunks(id, ready, &report.unloaded);
                let heard = |event: &str| self.routes.heard(&self.catalog, event);
                world_events::chunks(heard, &mut self.pending_events, id, &report);
                tracing::debug!(
                    minecraft.world.id = %id,
                    minecraft.world.chunk.ready = report.ready.len(),
                    minecraft.world.chunk.unloaded = report.unloaded.len(),
                    "chunks changed"
                );
                reports.insert(id.clone(), report);
            }
        }
        for (world, jobs) in jobs {
            self.note_jobs(world, jobs);
        }
        self.write_held();
        // With the chunks that were just published.
        self.publish_ticks(false);
        reports
    }

    /// The chunks that players stand in, by world.
    pub(crate) fn viewer_chunks(&self) -> BTreeMap<String, Vec<ChunkPos>> {
        let mut viewers: BTreeMap<String, Vec<ChunkPos>> = BTreeMap::new();
        for (entity, world) in &self.members {
            if let Some(p) = self.activity.positions.get(entity)
                && !self.generates_nothing(*entity, world)
            {
                let at = chunk_of(p.x, p.z);
                // Players share few worlds: the name is copied once for each.
                match viewers.get_mut(world) {
                    Some(there) => there.push(at),
                    None => drop(viewers.insert(world.clone(), vec![at])),
                }
            }
        }
        for (world, at) in self.portals.awaited() {
            viewers.entry(world.to_owned()).or_default().push(at);
        }
        viewers
    }

    /// The view distance of each chunk of [`Self::viewer_chunks`] where it is not the
    /// instance's: the most of those who stand in it.
    fn viewer_radii(&self) -> BTreeMap<String, BTreeMap<ChunkPos, u32>> {
        let mut radii: BTreeMap<String, BTreeMap<ChunkPos, u32>> = BTreeMap::new();
        if self.play.views.all_alike() {
            return radii;
        }
        let default = self.player_settings.view_distance;
        let mut take = |world: &str, at: ChunkPos, radius: u32| {
            let there = radii.entry(world.to_owned()).or_default();
            let most = there.entry(at).or_insert(radius);
            *most = radius.max(*most);
        };
        for (entity, world) in &self.members {
            if let Some(p) = self.activity.positions.get(entity)
                && !self.generates_nothing(*entity, world)
            {
                let radius = self.play.views.other(*entity).unwrap_or(default);
                take(world, chunk_of(p.x, p.z), radius);
            }
        }
        for (world, at) in self.portals.awaited() {
            take(world, at, default);
        }
        for world in radii.values_mut() {
            world.retain(|_, radius| *radius != default);
        }
        radii
    }

    /// Whether a spectator wants no chunks of its own, by `spectators_generate_chunks`. It
    /// sees those that others keep loaded, as in vanilla.
    fn generates_nothing(&self, player: EntityId, world: &str) -> bool {
        let spectator = self
            .worlds
            .with_row(player, |c| c.mode == GameMode::Spectator);
        spectator == Some(true)
            && self
                .chunks
                .get(world)
                .is_some_and(|c| !c.game_rules().bool(SPECTATORS_GENERATE_CHUNKS))
    }

    /// Saves every changed chunk, at shutdown.
    pub(crate) fn flush_chunks(&mut self) {
        let ids: Vec<String> = self.chunks.keys().cloned().collect();
        for id in &ids {
            self.finish_loads(id);
            self.settle_entities(id);
        }
        for (id, chunks) in &mut self.chunks {
            let took = chunks.flush(&self.pool);
            if !chunks.is_empty() {
                tracing::info!(
                    minecraft.world.id = %id,
                    minecraft.operation.duration = took.as_secs_f64(),
                    "chunks saved"
                );
            }
        }
    }
}
