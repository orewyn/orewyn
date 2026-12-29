//! Gives what happened to the claimed blocks of each world to their plugins, in one call for
//! each plugin and hook, in the same tick.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use orewyn_contracts::logs::{self, Quote};
use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::BlockView;
use orewyn_shared::world::packed;
use orewyn_shared::world::ticks::TickRandom;

use super::level::{Level, Stock};
use super::steps::Step;
use super::table::Start;
use crate::kernel::blocks::place::{side, within_block};
use crate::kernel::inventory::OFF_HAND;
use crate::kernel::item_flow::Cause;
use crate::kernel::plugin::PluginFault;
use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{GameMode, Hand, UseOnBlock};
use orewyn_contracts::{BlockHook, Part, PluginId};

/// Keeps the seeds of the calls apart from the draws of the ticks.
const SALT: u64 = 0xC1A1;

/// The most times that what plugins set gives them more to do before the rest waits.
const ROUNDS: u32 = 64;

impl State {
    /// Calls the plugins until nothing waits for them. Whether any was called.
    pub(crate) fn run_claimed(&mut self) -> bool {
        let mut called = false;
        for _ in 0..ROUNDS {
            let due: Vec<(String, Vec<Start>, Vec<Step>)> = self
                .chunks
                .iter_mut()
                .filter(|(_, c)| {
                    let claimed = &c.ticks.claimed;
                    !claimed.starts.is_empty() || !claimed.steps.is_empty()
                })
                .map(|(w, c)| {
                    let claimed = &mut c.ticks.claimed;
                    let starts = std::mem::take(&mut claimed.starts);
                    (w.clone(), starts, std::mem::take(&mut claimed.steps))
                })
                .collect();
            if due.is_empty() {
                break;
            }
            called = true;
            for (world, mut starts, mut steps) in due {
                // Each plugin's starts and steps, in the order they happened.
                starts.sort_by_key(|s| s.owner);
                for same in starts.chunk_by(|a, b| (a.owner, a.hook) == (b.owner, b.hook)) {
                    self.call_batch(&world, same);
                }
                steps.sort_by_key(|s| (s.owner, s.hook));
                for same in steps.chunk_by(|a, b| (a.owner, a.hook) == (b.owner, b.hook)) {
                    self.call_steps(&world, same);
                }
            }
        }
        called
    }

    fn call_batch(&mut self, world: &str, starts: &[Start]) {
        let Some(&Start { owner, hook, .. }) = starts.first() else {
            return;
        };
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
            writes: !matches!(ask, Ask::Station { .. }),
            written: BTreeSet::new(),
            wild,
            campfires: std::mem::take(&mut self.inventories.campfires),
            discs: BTreeSet::new(),
            fed: BTreeMap::new(),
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

    /// A player right-clicks a block with `held` in the hand that used it. Returns whether
    /// the plugin that claims the block took the use.
    pub(crate) fn use_claimed(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        held: Option<&ItemStack>,
    ) -> bool {
        let found = self.members.get(&player).and_then(|world| {
            let chunks = self.chunks.get(world)?;
            let state = BlockView::state(chunks, used.block)?;
            let owner = chunks.ticks.claimed.owner(state, BlockHook::Use)?;
            Some((world.clone(), owner))
        });
        let Some((world, owner)) = found else {
            return false;
        };
        let at = packed::block(used.block);
        let hand = (side(used.face) as u8, used.hand == Hand::Off);
        let item = held.map_or("", |h| h.kind.name.as_str());
        let player = self.handles.ensure(player);
        let ask = Ask::Use {
            at,
            player,
            hand,
            item: item.to_owned(),
        };
        let taken = self.lend(&world, owner, ask);
        self.run_claimed();
        matches!(taken, Some(Done::Taken(true)))
    }

    /// A use with the off hand, which reaches only the plugin that claims the block.
    pub(crate) fn use_off_hand(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
    ) -> Result<(), String> {
        let own = &self.inventory(player).own;
        let [main, off] =
            [36 + usize::from(hotbar), OFF_HAND].map(|slot| own.get(slot).and_then(Clone::clone));
        // Sneaking with something in a hand uses the item and not the block.
        let skips = self.body(player).stance.sneaking && (main.is_some() || off.is_some());
        // A client sends the off hand after any main-hand use that it expects to do nothing,
        // so an empty off hand would use the block twice.
        if skips || off.is_none() || self.game_mode(player) == GameMode::Spectator {
            return Ok(());
        }
        within_block(used.cursor).and_then(|()| self.may_change_all(player, [used.block]))?;
        if self.reaches(player, used.block) && self.use_claimed(player, used, off.as_ref()) {
            self.swing(player, Hand::Off);
        }
        Ok(())
    }
}
