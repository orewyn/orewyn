//! Lends the blocks of one world to a call of a plugin, and takes them back after it.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_contracts::logs::{self, Quote};
use orewyn_shared::world::ticks::TickRandom;

use super::level::{Level, Stock};
use crate::kernel::plugin::PluginFault;
use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::tick::State;
use orewyn_contracts::PluginId;

/// Keeps the seeds of the calls apart from the draws of the ticks.
const SALT: u64 = 0xC1A1;

impl State {
    /// Asks the plugin of the number `owner` with the blocks of a world lent to it.
    pub(crate) fn lend(&mut self, world: &str, owner: u16, ask: Ask) -> Option<Done> {
        let id: PluginId = self.claims.id(owner).cloned()?;
        let handle = self.handles.ensure_world(world);
        // The hook reads what was applied so far, as the other calls of a phase do.
        self.publish_spawned_names();
        self.worlds.publish_view();
        let wild = self.lend_wild(world);
        let slot = self
            .slots
            .iter()
            .find(|s| !s.pause.is_paused() && *s.id() == id);
        // A paused plugin has no slot: the chunks stay where they are.
        let Some((slot, mut chunks)) = slot.and_then(|s| Some((s, self.chunks.remove(world)?)))
        else {
            self.take_back_wild(wild);
            return None;
        };
        self.staged.called = true;
        let seed = TickRandom::new(&[
            chunks.seed().cast_unsigned(),
            SALT,
            chunks.now().cast_unsigned(),
        ])
        .next_u64();
        let changed = self.blocks.changed.remove(world).unwrap_or_default();
        let key = (id, world.to_owned());
        let held = self.claims.held.remove(&key).unwrap_or_default();
        chunks.live.items = Some(Arc::clone(&self.inventories.data));
        let stock = Stock {
            world: world.to_owned(),
            furnaces: std::mem::take(&mut self.inventories.furnaces),
            stands: std::mem::take(&mut self.inventories.stands),
            writes: !matches!(ask, Ask::Station { .. }),
            written: BTreeSet::new(),
            vehicles_read: Vec::new(),
            vehicles_written: Vec::new(),
            wild,
            campfires: std::mem::take(&mut self.inventories.campfires),
            discs: BTreeSet::new(),
            fed: BTreeMap::new(),
            composting: matches!(ask, Ask::Compost { .. }),
            keep_out: ask.keep_out(),
        };
        let mut level = Box::new(Level::new(handle, chunks, changed, held, stock));
        level.owner = owner;
        level.asking = self.claims.asking;
        let in_tick = std::mem::replace(&mut level.chunks.live.pistons.in_tick, true);
        let (level, result) = slot.claimed(level, seed, ask, self.cfg.call_deadline);
        // The call gives back what it was lent.
        let mut level = level?;
        level.release();
        level.chunks.live.pistons.in_tick = in_tick;
        let Level {
            chunks,
            changed,
            held,
            written,
            stock,
            wanted,
            ..
        } = *level;
        self.chunks.insert(world.to_owned(), chunks);
        self.blocks.changed.insert(world.to_owned(), changed);
        // A new copy after a trap holds nothing; its requests say so with version 0.
        self.claims.held.insert(key, held);
        let done = answered(slot.id(), result);
        // Last: the slot is borrowed until here.
        self.take_back(stock);
        for pos in written {
            self.block_entity_written(world, pos);
        }
        self.answer_wanted(world, owner, wanted);
        done
    }
}

/// What the plugin `id` said, with its fault logged.
fn answered(id: &PluginId, result: Result<Done, PluginFault>) -> Option<Done> {
    match result {
        Ok(done) => Some(done),
        Err(PluginFault::Failed(why)) => {
            if let Some(why) = logs::quote(id, Quote::Fault, why) {
                tracing::warn!(plugin.id = %id, exception.message = %why, "a block hook failed");
            }
            None
        }
        Err(PluginFault::Late) => {
            if let Some(why) = logs::quote(id, Quote::Fault, "no answer in time") {
                tracing::warn!(
                    plugin.id = %id,
                    exception.message = %why,
                    "the tick stopped waiting for a claimed block"
                );
            }
            None
        }
        Err(PluginFault::Trap(_)) => None,
    }
}
