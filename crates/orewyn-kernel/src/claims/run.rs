//! Gives what happened to the claimed blocks of each world to their plugins, in one call for
//! each plugin and hook, in the same tick.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_contracts::logs::{self, Quote};
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::ticks::TickRandom;

use super::HeldNote;
use super::level::{Level, Stock};
use super::steps::Step;
use super::table::Start;
use crate::kernel::commands::{Run, Source};
use crate::kernel::item_flow::Cause;
use crate::kernel::plugin::PluginFault;
use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::tick::State;
use crate::model::command::Invocation;
use orewyn_contracts::{BlockHook, Part, PluginId};

/// Keeps the seeds of the calls apart from the draws of the ticks.
const SALT: u64 = 0xC1A1;

/// The most times that what plugins set gives them more to do before the rest waits.
const ROUNDS: u32 = 64;

/// The most starts that one call gets. What is left goes to further calls of the same tick,
/// so that a long tick does not pass the deadline of one call
/// ([ADR-2934](../../../../docs/adr/ADR-2934-a-long-batch-is-cut-by-count.md)).
const BATCH: usize = 256;

/// What waits for the plugins in one world.
struct Due {
    world: String,
    starts: Vec<Start>,
    steps: Vec<Step>,
    holds: Vec<HeldNote>,
}

impl State {
    /// Runs a built-in command, and then gives the plugins what it did to their blocks, so
    /// that they see the world as it was before the next command changes it, as vanilla's
    /// blocks do.
    ///
    /// `ponytail:` one command that sets many blocks, such as `fill`, sets all of them before
    /// the first hook, where vanilla runs each block's hook inside its set. Upgrade path: run
    /// the hooks after each block of `fill` and `clone`.
    pub(crate) fn run_then_react(&mut self, run: Run, source: &Source, invocation: &Invocation) {
        run(self, source, invocation);
        self.run_claimed();
    }

    /// Calls the plugins until nothing waits for them. Whether any was called.
    pub(crate) fn run_claimed(&mut self) -> bool {
        let mut called = false;
        for _ in 0..ROUNDS {
            let due: Vec<Due> = self
                .chunks
                .iter_mut()
                .filter(|(_, c)| {
                    let claimed = &c.ticks.claimed;
                    !claimed.starts.is_empty()
                        || !claimed.steps.is_empty()
                        || !claimed.holds.is_empty()
                })
                .map(|(w, c)| {
                    let claimed = &mut c.ticks.claimed;
                    Due {
                        world: w.clone(),
                        starts: std::mem::take(&mut claimed.starts),
                        steps: std::mem::take(&mut claimed.steps),
                        holds: std::mem::take(&mut claimed.holds),
                    }
                })
                .collect();
            if due.is_empty() {
                break;
            }
            called = true;
            for Due {
                world,
                mut starts,
                mut steps,
                mut holds,
            } in due
            {
                // Each plugin's starts and steps, in the order they happened.
                starts.sort_by_key(|s| s.owner);
                for same in starts.chunk_by(|a, b| (a.owner, a.hook) == (b.owner, b.hook)) {
                    // Containers are filled in the kernel, with no call to cut.
                    for batch in same.chunks(BATCH) {
                        self.call_batch(&world, batch);
                    }
                }
                steps.sort_by_key(|s| (s.owner, s.hook));
                for same in steps.chunk_by(|a, b| (a.owner, a.hook) == (b.owner, b.hook)) {
                    self.call_steps(&world, same);
                }
                holds.sort_by(|a, b| (&a.plugin, a.ended).cmp(&(&b.plugin, b.ended)));
                for same in holds.chunk_by(|a, b| (&a.plugin, a.ended) == (&b.plugin, b.ended)) {
                    self.call_holds(&world, same);
                }
            }
        }
        called
    }

    fn call_batch(&mut self, world: &str, starts: &[Start]) {
        let Some(&Start { owner, hook, .. }) = starts.first() else {
            return;
        };
        if hook == BlockHook::Loot {
            self.fill_waiting(world, starts);
            return;
        }
        let words: Vec<u64> = starts
            .iter()
            .flat_map(|s| [Some(s.at), s.data])
            .flatten()
            .collect();
        let ask = Ask::Hook {
            hook,
            starts: words,
        };
        self.lend(world, owner, ask);
    }

    fn call_steps(&mut self, world: &str, steps: &[Step]) {
        let Some(&Step { owner, hook, .. }) = steps.first() else {
            return;
        };
        let steps = steps.iter().map(|s| s.footstep.clone()).collect();
        self.lend(world, owner, Ask::Steps { hook, steps });
    }

    /// Asks the plugin of the number `owner` with the blocks of a world lent to it.
    pub(super) fn lend(&mut self, world: &str, owner: u16, ask: Ask) -> Option<Done> {
        let id: PluginId = self.claims.id(owner).cloned()?;
        let handle = self.handles.ensure_world(world);
        // The hook reads what was applied so far, as the other calls of a phase do.
        self.worlds.publish_view();
        let wild = self.lend_wild(world);
        let slot = self
            .slots
            .iter()
            .find(|s| !s.pause.is_paused() && *s.id() == id);
        // A paused plugin has no slot: the chunks stay where they are.
        let Some((slot, chunks)) = slot.and_then(|s| Some((s, self.chunks.remove(world)?))) else {
            self.take_back_wild(wild);
            return None;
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
        let mut chunks = chunks;
        chunks.live.items = Some(Arc::clone(&self.inventories.data));
        let loot = self.worlds.loot_book();
        let stock = Stock {
            world: world.to_owned(),
            furnaces: std::mem::take(&mut self.inventories.furnaces),
            stands: std::mem::take(&mut self.inventories.stands),
            loot: loot.filter(|_| self.cfg.parts.on(Part::Loot)),
            maps: self.inventories.maps.clone(),
            writes: !matches!(ask, Ask::Station { .. }),
            written: BTreeSet::new(),
            wild,
            campfires: std::mem::take(&mut self.inventories.campfires),
            discs: BTreeSet::new(),
            fed: BTreeMap::new(),
            composting: matches!(ask, Ask::Compost { .. }),
            keep_out: ask.keep_out(),
        };
        let mut level = Box::new(Level::new(handle, chunks, changed, held, stock));
        let in_tick = std::mem::replace(&mut level.chunks.live.pistons.in_tick, true);
        let (level, result) = slot.claimed(level, seed, ask, self.cfg.call_deadline);
        // The call gives back what it was lent.
        let mut level = level?;
        level.chunks.live.pistons.in_tick = in_tick;
        let Level {
            chunks,
            changed,
            held,
            written,
            stock,
            ..
        } = *level;
        self.chunks.insert(world.to_owned(), chunks);
        self.blocks.changed.insert(world.to_owned(), changed);
        // A new copy after a trap holds nothing; its requests say so with version 0.
        self.claims.held.insert(key, held);
        let done = match result {
            Ok(done) => Some(done),
            Err(PluginFault::Failed(why)) => {
                if let Some(why) = logs::quote(slot.id(), Quote::Fault, why) {
                    tracing::warn!(plugin.id = %slot.id(), exception.message = %why, "a block hook failed");
                }
                None
            }
            Err(PluginFault::Late) => {
                if let Some(why) = logs::quote(slot.id(), Quote::Fault, "no answer in time") {
                    tracing::warn!(
                        plugin.id = %slot.id(),
                        exception.message = %why,
                        "the tick stopped waiting for a claimed block"
                    );
                }
                None
            }
            Err(PluginFault::Trap(_)) => None,
        };
        // Last: the slot is borrowed until here.
        self.take_back(stock);
        for pos in written {
            self.block_entity_written(world, pos);
        }
        done
    }

    /// Takes back what was lent beside the chunks, and does what follows the writes of
    /// containers: viewers see them, furnaces, brewing stands, campfires and jukeboxes go on
    /// with them, and composters take their items.
    fn take_back(&mut self, stock: Stock) {
        self.inventories.furnaces = stock.furnaces;
        self.inventories.stands = stock.stands;
        self.take_back_wild(stock.wild);
        self.inventories.campfires = stock.campfires;
        for pos in stock.discs {
            self.play_disc(&stock.world, pos);
        }
        for (pos, stack) in stock.fed {
            self.compost(&stock.world, pos, stack);
        }
        for pos in stock.written {
            let chunk = ChunkPos::of_block(pos[0], pos[2]);
            self.blocks.stored.insert((stock.world.clone(), chunk));
            self.block_flow(&stock.world, pos, None, Cause::Plugin);
            self.block_entity_written(&stock.world, pos);
        }
    }
}
