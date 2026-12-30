//! Composters that plugins reach: the slot of a claim call, and the items that go to the plugin
//! that claims a composter. Taking the bone meal applies at once. An item that goes in is
//! composted after the call, where the provider or the claimant of the composter can be asked.

use orewyn_contracts::BlockHook;
use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::packed;

use super::level::Level;
use crate::kernel::blocks::write::Editor;
use crate::kernel::inventory::composter_slot::{self, Asked};
use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::tick::State;
use crate::model::item::ItemStack;

impl Level {
    pub(super) fn set_composter(
        &mut self,
        pos: Pos,
        level: u8,
        writes: &[(u8, Option<ItemStack>)],
    ) -> Result<(), String> {
        let Some((_, stack)) = writes.iter().find(|w| w.0 == 0) else {
            return Ok(());
        };
        let items = self.items()?;
        let state = self.chunks.state(pos);
        let claimed = state
            .and_then(|s| self.chunks.ticks.claimed.owner(s, BlockHook::Compost))
            .is_some();
        match composter_slot::asked(&items, level, stack.as_ref(), claimed)? {
            Asked::Nothing => {}
            Asked::Take => {
                let state = self.chunks.registry().and_then(composter_slot::emptied);
                if let Some(state) = state {
                    Editor::new(&mut self.chunks, &mut self.changed).set(pos, state, true);
                }
            }
            Asked::Feed(stack) => {
                // The hook would be asked again after each of its own calls, without end.
                if claimed && self.stock.composting {
                    return Err("a compost hook feeds no claimed composter".to_owned());
                }
                if !claimed && state.and_then(|s| self.chunks.behaviour(s)).is_none() {
                    return Err("nothing composts in this composter".to_owned());
                }
                if self.stock.fed.contains_key(&pos) {
                    return Err("a composter takes one item in a call".to_owned());
                }
                self.stock.fed.insert(pos, stack);
            }
        }
        Ok(())
    }
}

impl State {
    /// Asks the plugin that claims the composter at `pos` whether one `item` goes into it.
    /// `None` where no plugin claims it; a plugin that fails takes nothing.
    pub(crate) fn compost_claimed(&mut self, world: &str, pos: Pos, item: &str) -> Option<bool> {
        let chunks = self.chunks.get(world)?;
        let state = BlockView::state(chunks, pos)?;
        let owner = chunks.ticks.claimed.owner(state, BlockHook::Compost)?;
        let ask = Ask::Compost {
            at: packed::block(pos.into()),
            item: item.to_owned(),
        };
        let done = self.lend(world, owner, ask);
        Some(matches!(done, Some(Done::Taken(true))))
    }
}
