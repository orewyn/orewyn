//! The kernel's side of the worlds: taking the queue and updating the directory.

use super::{Op, Sent, WorldRow, Worlds};
use crate::store::EntityId;

impl Worlds {
    /// The changes and bus messages asked for since the last call.
    pub(crate) fn take(&self) -> (Vec<Op>, Vec<Sent>) {
        let Ok(mut q) = self.queue.lock() else {
            return (Vec::new(), Vec::new());
        };
        q.this_tick.clear();
        (std::mem::take(&mut q.ops), std::mem::take(&mut q.bus))
    }

    pub(crate) fn add_world(&self, id: &str, spawn: (f64, f64, f64), persistent: bool) {
        let handle = self.handles.ensure_world(id);
        if let (Ok(mut d), Ok(mut q)) = (self.dir.write(), self.queue.lock()) {
            q.pending.remove(id);
            d.worlds.insert(
                id.to_owned(),
                WorldRow {
                    spawn,
                    persistent,
                    players: 0,
                    handle,
                },
            );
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
    }

    pub(crate) fn forget(&self, entity: EntityId) {
        let Ok(mut d) = self.dir.write() else { return };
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
