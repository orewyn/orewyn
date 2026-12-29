//! The kernel's side of the worlds: taking the queue and updating the directory.

use super::plugin_data;
use super::share::Share;
use super::{Op, Queue, WorldRow, Worlds};
use crate::kernel::store::EntityId;
use crate::model::InstanceFacts;
use std::sync::{Arc, PoisonError};

/// By sender, then in the order that sender asked, whatever thread ran first.
fn in_order(mut ops: Vec<((String, u64, u64), Op)>) -> Vec<(String, Op)> {
    ops.sort_by(|a, b| a.0.cmp(&b.0));
    ops.into_iter().map(|((by, _, _), op)| (by, op)).collect()
}

impl Worlds {
    /// Holds what a reload of the data packs read until the tick takes it.
    pub fn put_data_swap(&self, swap: crate::kernel::Swap) {
        *self.swap.lock().unwrap_or_else(PoisonError::into_inner) = Some(swap);
    }

    pub(crate) fn take_data_swap(&self) -> Option<crate::kernel::Swap> {
        self.swap
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Gives the loot tables that `host:loot` answers with.
    pub fn set_loot_book(&self, book: Arc<dyn orewyn_shared::world::loot::LootBook>) {
        self.loot.set(Some(book));
    }

    /// The loot tables, when this instance has them.
    #[must_use]
    pub fn loot_book(&self) -> Option<Arc<dyn orewyn_shared::world::loot::LootBook>> {
        self.loot.read().ok().and_then(|l| (**l).clone())
    }

    /// Gives the facts of blocks and items that `host:registry` answers with.
    pub fn set_facts(&self, facts: Arc<dyn orewyn_shared::world::facts::Facts>) {
        self.facts.set(Some(facts));
    }

    /// The facts of blocks and items, when this instance has them.
    #[must_use]
    pub fn facts(&self) -> Option<Arc<dyn orewyn_shared::world::facts::Facts>> {
        self.facts.read().ok().and_then(|f| (**f).clone())
    }

    /// Changes what plugins read about the running instance, from the next view.
    pub(crate) fn set_instance_facts(&self, change: impl FnOnce(&mut InstanceFacts)) {
        let Ok(mut held) = self.instance.write() else {
            return;
        };
        let mut next = InstanceFacts::clone(&held);
        change(&mut next);
        // Writing unshares the table, which makes the next view a new one.
        if *held != next {
            *held = next;
        }
    }

    /// What plugins read about the running instance.
    pub fn instance_facts(&self) -> Arc<InstanceFacts> {
        self.instance.share()
    }

    /// The changes asked for since the last call, which ends the tick's shares of the askers.
    pub(crate) fn take(&self) -> Vec<(String, Op)> {
        let Ok(mut q) = self.queue.lock() else {
            return Vec::new();
        };
        q.share = Share::default();
        self.drain(&mut q)
    }

    /// The changes asked for so far, without ending the tick of the askers.
    pub(crate) fn take_ops(&self) -> Vec<(String, Op)> {
        let Ok(mut q) = self.queue.lock() else {
            return Vec::new();
        };
        self.drain(&mut q)
    }

    /// Takes the queue. What it held stays readable until [`Worlds::publish_applied`].
    fn drain(&self, q: &mut Queue) -> Vec<(String, Op)> {
        let ops = in_order(std::mem::take(&mut q.ops));
        q.signal.set(q.anything_waits());
        self.flight.take_in(ops.iter().map(|(_, op)| op));
        q.data = plugin_data::Waiting::default();
        // A wake that is taken is delivered, so the next one is a new one.
        q.share.woken.clear();
        let saving = std::mem::take(&mut q.saving);
        q.saving_taken.extend(saving);
        if let Ok(mut tickets) = self.tickets.lock() {
            tickets.take_asked();
        }
        self.writes_taken();
        ops
    }

    /// A view shows all that was taken and applied.
    pub(super) fn applied_shown(&self) {
        let Ok(mut q) = self.queue.lock() else {
            return;
        };
        q.added.clear();
        q.saving_taken.clear();
        if let Ok(mut tickets) = self.tickets.lock() {
            tickets.forget_taken();
        }
    }

    /// The kernel is about to publish what changed in its tables.
    pub(crate) fn seal_writes(&self) {
        self.flight.seal();
    }

    /// Where the players of a world appear.
    pub(crate) fn spawn(&self, id: &str) -> Option<(f64, f64, f64)> {
        self.dir.read().ok()?.worlds.get(id).map(|w| w.spawn)
    }

    pub(crate) fn add_world(&self, id: &str, spawn: (f64, f64, f64), persistent: bool) {
        let handle = self.handles.ensure_world(id);
        if let (Ok(mut d), Ok(mut q)) = (self.dir.write(), self.queue.lock()) {
            let copy = q.pending.remove(id);
            if let Some(copy) = copy {
                q.added.insert(id.to_owned(), copy);
            }
            let copy = copy.unwrap_or_default();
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
        // An older view can ask to create a world that is there: its handle stays.
        if self.row(id).is_none() {
            self.handles.release_world(id);
        }
    }

    pub(crate) fn remove_world(&self, id: &str) {
        if let Ok(mut q) = self.queue.lock() {
            q.added.remove(id);
        }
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
