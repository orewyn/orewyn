//! A dispenser that faces a claimed block asks its plugin before it uses or throws an item.

use orewyn_shared::world::behaviour::{BlockView, DispenseAnswer, Held, Pos};
use orewyn_shared::world::packed;

use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::tick::State;
use orewyn_contracts::BlockHook;

impl State {
    /// What the block at `at` does to the `item` of a dispenser that faces `facing`.
    /// `None` where no plugin claims the block, or the one that does lets the item be.
    pub(crate) fn dispense_claimed(
        &mut self,
        world: &str,
        at: Pos,
        facing: u8,
        item: &str,
    ) -> Option<DispenseAnswer> {
        let chunks = self.chunks.get(world)?;
        let state = BlockView::state(chunks, at)?;
        let owner = chunks.ticks.claimed.owner(state, BlockHook::Dispense)?;
        let ask = Ask::Dispense {
            at: packed::block(at.into()),
            facing,
            item: item.to_owned(),
        };
        let Some(Done::Dispense(answer)) = self.lend(world, owner, ask) else {
            return None;
        };
        match answer {
            // An item that does not exist would use one up and give nothing for it.
            Some(DispenseAnswer::Used(Held::Becomes(name)))
                if self.inventories.data.table.get(&name).is_none() =>
            {
                tracing::warn!(
                    exception.message = %name,
                    "a claimed block turned a dispensed item into no item"
                );
                Some(DispenseAnswer::Used(Held::Keep))
            }
            answer => answer,
        }
    }
}
