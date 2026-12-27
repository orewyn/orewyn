//! The kernel's side of the worlds: taking the queue and updating the directory.

use super::plugin_data;
use super::{Op, WorldRow, Worlds};
use crate::kernel::store::EntityId;

/// By sender, then in the order that sender asked, whatever thread ran first.
fn in_order(mut ops: Vec<((String, u64, u64), Op)>) -> Vec<(String, Op)> {
    ops.sort_by(|a, b| a.0.cmp(&b.0));
    ops.into_iter().map(|((by, _, _), op)| (by, op)).collect()
}

impl Worlds {
    /// Gives the facts of blocks and items that `host:registry` answers with.
    pub fn set_facts(&self, facts: std::sync::Arc<dyn orewyn_shared::world::facts::Facts>) {
        if let Ok(mut held) = self.facts.write() {
            *held = Some(facts);
        }
    }

    /// The facts of blocks and items, when this instance has them.
    #[must_use]
    pub fn facts(&self) -> Option<std::sync::Arc<dyn orewyn_shared::world::facts::Facts>> {
        self.facts.read().ok().and_then(|f| (**f).clone())
    }

    /// The changes asked for since the last call.
    pub(crate) fn take(&self) -> Vec<(String, Op)> {
        let Ok(mut q) = self.queue.lock() else {
            return Vec::new();
        };
        if let Ok(mut tickets) = self.tickets.lock() {
            tickets.forget_asked();
        }
        q.sounds.clear();
        q.data = plugin_data::Waiting::default();
        q.op_seq.clear();
        q.saving.clear();
        self.writes_taken();
        in_order(std::mem::take(&mut q.ops))
    }

    /// The changes asked for so far, without ending the tick of the askers.
    pub(crate) fn take_ops(&self) -> Vec<(String, Op)> {
        let Ok(mut q) = self.queue.lock() else {
            return Vec::new();
        };
        self.writes_taken();
        in_order(std::mem::take(&mut q.ops))
    }

    /// Where the players of a world appear.
    pub(crate) fn spawn(&self, id: &str) -> Option<(f64, f64, f64)> {
        self.dir.read().ok()?.worlds.get(id).map(|w| w.spawn)
    }

    pub(crate) fn add_world(&self, id: &str, spawn: (f64, f64, f64), persistent: bool) {
        let handle = self.handles.ensure_world(id);
        if let (Ok(mut d), Ok(mut q)) = (self.dir.write(), self.queue.lock()) {
            let copy = q.pending.remove(id).unwrap_or_default();
            d.worlds.insert(
                id.to_owned(),
                WorldRow {
                    spawn,
                    persistent,
                    players: 0,
                    handle,
                    copy,
                    saved: false,
                    seed: 0,
                },
            );
        }
    }

    /// Notes the seed of a loaded world.
    pub(crate) fn set_seed(&self, id: &str, seed: i64) {
        if let Ok(mut d) = self.dir.write()
            && let Some(row) = d.worlds.get_mut(id)
        {
            row.seed = seed;
        }
    }

    /// Marks a loaded world as a saved one, which storage is written for.
    pub(crate) fn mark_saved(&self, id: &str) {
        if let Ok(mut d) = self.dir.write()
            && let Some(row) = d.worlds.get_mut(id)
        {
            row.saved = true;
        }
        self.set_written(id, true);
    }

    /// Forgets the chunks of a world that unloads or resets.
    pub(crate) fn drop_chunks(&self, id: &str) {
        let gone = self.chunks.write().ok().and_then(|mut s| {
            if let Ok(mut versions) = self.versions.write() {
                versions.forget_world(id);
            }
            s.remove(id)
        });
        if let Some(chunks) = gone {
            self.paths_changed(id, chunks.keys().copied());
        }
    }

    pub(crate) fn drop_pending(&self, id: &str) {
        if let Ok(mut q) = self.queue.lock() {
            q.pending.remove(id);
        }
        self.handles.release_world(id);
    }

    pub(crate) fn remove_world(&self, id: &str) {
        if let Ok(mut d) = self.dir.write() {
            d.worlds.remove(id);
        }
        self.handles.release_world(id);
    }

    pub(crate) fn place(&self, entity: EntityId, world: &str) {
        let Ok(mut d) = self.dir.write() else { return };
        if let Some(old) = d.player_world.insert(entity, world.to_owned())
            && let Some(w) = d.worlds.get_mut(&old)
        {
            w.players = w.players.saturating_sub(1);
        }
        if let Some(w) = d.worlds.get_mut(world) {
            w.players += 1;
        }
        d.player_client.entry(entity).or_default();
    }

    pub(crate) fn forget(&self, entity: EntityId) {
        self.forget_placeholders(entity);
        let Ok(mut d) = self.dir.write() else { return };
        d.player_client.remove(&entity);
        if let Some(old) = d.player_world.remove(&entity)
            && let Some(w) = d.worlds.get_mut(&old)
        {
            w.players = w.players.saturating_sub(1);
        }
    }

    pub(crate) fn players_in(&self, world: &str) -> Vec<EntityId> {
        self.dir
            .read()
            .map(|d| {
                d.player_world
                    .iter()
                    .filter(|(_, w)| w.as_str() == world)
                    .map(|(e, _)| *e)
                    .collect()
            })
            .unwrap_or_default()
    }
}

impl crate::kernel::tick::State {
    /// Puts a loading world into the directory that plugins read.
    pub(crate) fn list_world(&self, info: &crate::model::WorldInfo, persistent: bool) {
        self.worlds.add_world(&info.id, info.spawn, persistent);
        let chunks = self.chunks.get(&info.id);
        let seed = chunks.map_or(0, crate::kernel::chunks::WorldChunks::seed);
        self.worlds.set_seed(&info.id, seed);
    }
}
