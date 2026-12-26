//! Gives the claimed random ticks of each world to their plugins, in one call for each
//! plugin and world.

use std::collections::BTreeMap;

use orewyn_shared::world::ticks::TickRandom;

use super::level::Level;
use crate::kernel::plugin::PluginFault;
use crate::kernel::tick::State;

/// Keeps the seeds of the calls apart from the draws of the ticks.
const SALT: u64 = 0xC1A1;

/// The claimed blocks that random ticks picked in one world: the plugin's number and the
/// packed position.
type Picked = (String, Vec<(u16, u64)>);

impl State {
    /// Calls the plugins that claim the picked blocks.
    pub(crate) fn run_claimed(&mut self, picked: Vec<Picked>) {
        for (world, picks) in picked {
            // Each plugin's ticks, in the order of the picks.
            let mut by_owner: BTreeMap<u16, Vec<u64>> = BTreeMap::new();
            for (owner, at) in picks {
                by_owner.entry(owner).or_default().push(at);
            }
            for (owner, ticks) in by_owner {
                self.call_claimant(&world, owner, &ticks);
            }
        }
    }

    fn call_claimant(&mut self, world: &str, owner: u16, ticks: &[u64]) {
        let Some(id) = self.claims.id(owner).cloned() else {
            return;
        };
        let handle = self.handles.ensure_world(world);
        let slot = self
            .slots
            .iter_mut()
            .find(|s| s.on && s.world.is_none() && *s.id() == id);
        let (Some(slot), Some(chunks)) = (slot, self.chunks.remove(world)) else {
            return;
        };
        let seed = TickRandom::new(&[
            chunks.seed().cast_unsigned(),
            SALT,
            chunks.now().cast_unsigned(),
        ])
        .next_u64();
        let changed = self.blocks.changed.remove(world).unwrap_or_default();
        let key = (id, world.to_owned());
        let held = self.claims.held.remove(&key).unwrap_or_default();
        let mut level = Box::new(Level::new(handle, chunks, changed, held));
        level.chunks.live.pistons.in_tick = true;
        let mut lent = Some(level);
        let result = slot.instance.random_ticks(&mut lent, seed, ticks);
        // The call gives back what it was lent.
        let Some(mut level) = lent else {
            return;
        };
        level.chunks.live.pistons.in_tick = false;
        let Level {
            chunks,
            changed,
            held,
            ..
        } = *level;
        self.chunks.insert(world.to_owned(), chunks);
        self.blocks.changed.insert(world.to_owned(), changed);
        // A new copy after a trap holds nothing; its requests say so with version 0.
        self.claims.held.insert(key, held);
        if let Err(PluginFault::Failed(why)) = result {
            tracing::warn!(plugin.id = %slot.id(), exception.message = %why, "the random ticks failed");
        }
    }
}
