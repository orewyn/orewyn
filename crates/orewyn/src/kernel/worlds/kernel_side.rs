//! The kernel's side of the worlds: taking the queue and updating the directory.

use super::plugin_data;
use super::{Op, Sent, WorldRow, Worlds};
use crate::kernel::store::EntityId;

/// By sender, then in the order that sender asked, whatever thread ran first.
fn in_order(mut ops: Vec<((String, String, u64, u64), Op)>) -> Vec<Op> {
    ops.sort_by(|a, b| a.0.cmp(&b.0));
    ops.into_iter().map(|(_, op)| op).collect()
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
        self.facts.read().ok().and_then(|f| f.clone())
    }

    /// The changes and bus messages asked for since the last call.
    pub(crate) fn take(&self) -> (Vec<Op>, Vec<Sent>) {
        let Ok(mut q) = self.queue.lock() else {
            return (Vec::new(), Vec::new());
        };
        if let Ok(mut tickets) = self.tickets.lock() {
            tickets.forget_asked();
        }
        q.this_tick.clear();
        q.sounds.clear();
        q.data = plugin_data::Waiting::default();
        q.op_seq.clear();
        q.saving.clear();
        let ops = std::mem::take(&mut q.ops);
        (in_order(ops), std::mem::take(&mut q.bus))
    }

    /// The changes asked for so far, without ending the tick of the askers.
    pub(crate) fn take_ops(&self) -> Vec<Op> {
        let Ok(mut q) = self.queue.lock() else {
            return Vec::new();
        };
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
                },
            );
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
            self.paths_changed(id, chunks.into_keys());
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

    /// Replaces the region of each player.
    pub(crate) fn set_regions(&self, regions: std::collections::BTreeMap<EntityId, (String, u64)>) {
        if let Ok(mut d) = self.dir.write() {
            d.player_region = regions;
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

/// Puts bus messages in delivery order: by plugin, destination world, source
/// world, then the sender's sequence number. The order does not depend on
/// the order in which the copies ran.
pub(crate) fn sort_bus(bus: &mut [Sent]) {
    bus.sort_by(|a, b| {
        (&a.plugin, &a.to, a.to_region, &a.from, a.from_region, a.seq).cmp(&(
            &b.plugin,
            &b.to,
            b.to_region,
            &b.from,
            b.from_region,
            b.seq,
        ))
    });
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::{Sent, sort_bus};

    fn sent(from: &str, seq: u64) -> Sent {
        Sent {
            plugin: "a:p".to_owned(),
            from: from.to_owned(),
            from_region: 0,
            to: "x:dest".to_owned(),
            to_region: 0,
            seq,
            payload: Vec::new(),
        }
    }

    proptest! {
        /// Whatever order the sends were made in, delivery is by source world, then sequence.
        #[test]
        fn delivery_is_sorted_by_source_world_then_sequence(
            sends in proptest::collection::vec(("[a-c]:[a-c]", 1u64..50), 0..40),
            seed in any::<u64>(),
        ) {
            let mut unique: Vec<(String, u64)> = sends;
            unique.sort();
            unique.dedup();
            let canonical: Vec<Sent> = unique.iter().map(|(f, s)| sent(f, *s)).collect();
            // A deterministic shuffle: sort by a hash of the seed and the position.
            let mut shuffled = canonical.clone();
            shuffled.sort_by_key(|m| {
                m.seq.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ seed ^ u64::from(m.from.as_bytes()[0])
            });
            sort_bus(&mut shuffled);
            prop_assert_eq!(shuffled, canonical);
        }
    }
}
