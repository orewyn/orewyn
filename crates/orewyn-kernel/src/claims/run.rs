//! Gives what happened to the claimed blocks of each world to their plugins, in one call for
//! each plugin and hook, in the same tick.

use orewyn_contracts::logs::{self, Quote};
use orewyn_shared::world::behaviour::{BONE_MEAL, BlockView, Effect, Pos};
use orewyn_shared::world::packed;
use orewyn_shared::world::ticks::TickRandom;

use super::level::Level;
use super::table::Start;
use crate::kernel::blocks::effects::Cue;
use crate::kernel::blocks::place::{side, within_block};
use crate::kernel::inventory::OFF_HAND;
use crate::kernel::plugin::PluginFault;
use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{GameMode, Hand, UseOnBlock};
use orewyn_contracts::{BlockHook, PluginId};

/// Keeps the seeds of the calls apart from the draws of the ticks.
const SALT: u64 = 0xC1A1;

/// The most times that what plugins set gives them more to do before the rest waits.
const ROUNDS: u32 = 64;

impl State {
    /// Calls the plugins until nothing waits for them.
    pub(crate) fn run_claimed(&mut self) {
        for _ in 0..ROUNDS {
            let due: Vec<(String, Vec<Start>)> = self
                .chunks
                .iter_mut()
                .filter(|(_, c)| !c.ticks.claimed.starts.is_empty())
                .map(|(w, c)| (w.clone(), std::mem::take(&mut c.ticks.claimed.starts)))
                .collect();
            if due.is_empty() {
                return;
            }
            for (world, mut starts) in due {
                // Each plugin's starts, in the order they happened.
                starts.sort_by_key(|s| s.owner);
                for same in starts.chunk_by(|a, b| (a.owner, a.hook) == (b.owner, b.hook)) {
                    self.call_batch(&world, same);
                }
            }
        }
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

    /// Asks the plugin of the number `owner` with the blocks of a world lent to it.
    pub(super) fn lend(&mut self, world: &str, owner: u16, ask: Ask) -> Option<Done> {
        let id: PluginId = self.claims.id(owner).cloned()?;
        let handle = self.handles.ensure_world(world);
        // The hook reads what was applied so far, as the other calls of a phase do.
        self.worlds.publish_view();
        let slot = self
            .slots
            .iter_mut()
            .find(|s| !s.pause.is_paused() && *s.id() == id);
        let (Some(slot), Some(chunks)) = (slot, self.chunks.remove(world)) else {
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
        let mut level = Box::new(Level::new(handle, chunks, changed, held));
        let in_tick = std::mem::replace(&mut level.chunks.live.pistons.in_tick, true);
        let mut lent = Some(level);
        let result = slot.claimed(&mut lent, seed, ask);
        // The call gives back what it was lent.
        let mut level = lent?;
        level.chunks.live.pistons.in_tick = in_tick;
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
        match result {
            Ok(done) => Some(done),
            Err(PluginFault::Failed(why)) => {
                if let Some(why) = logs::quote(slot.id(), Quote::Fault, why) {
                    tracing::warn!(plugin.id = %slot.id(), exception.message = %why, "a block hook failed");
                }
                None
            }
            Err(_) => None,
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

    /// The number of the plugin that claims bone meal on the block at `pos`.
    pub(crate) fn meal_owner(&self, world: &str, pos: Pos) -> Option<u16> {
        let chunks = self.chunks.get(world)?;
        let state = BlockView::state(chunks, pos)?;
        chunks.ticks.claimed.owner(state, BlockHook::BoneMeal)
    }

    /// Gives bone meal to the block at `pos`, if a plugin claims that of it: whether the block
    /// took it, or `None` where the rule of the core stands.
    pub(crate) fn meal_claimed(&mut self, world: &str, pos: Pos) -> Option<bool> {
        let owner = self.meal_owner(world, pos)?;
        let at = packed::block(pos);
        let taken = matches!(
            self.lend(world, owner, Ask::BoneMeal { at }),
            Some(Done::Taken(true))
        );
        if taken {
            let particles = Effect::Level {
                event: BONE_MEAL,
                data: 15,
            };
            let changed = self.blocks.changed.entry(world.to_owned()).or_default();
            changed.cues.push(Cue::new(pos, particles));
        }
        self.run_claimed();
        Some(taken)
    }
}
