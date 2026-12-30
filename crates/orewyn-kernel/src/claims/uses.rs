//! The clicks that reach the plugin that claims a block.

use orewyn_contracts::BlockHook;

use crate::kernel::blocks::place::{side, within_block};
use crate::kernel::inventory::OFF_HAND;
use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{GameMode, Hand, UseOnBlock};

impl State {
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
            let state = orewyn_shared::world::behaviour::BlockView::state(chunks, used.block)?;
            let owner = chunks.ticks.claimed.owner(state, BlockHook::Use)?;
            Some((world.clone(), owner))
        });
        let Some((world, owner)) = found else {
            return false;
        };
        let at = orewyn_shared::world::packed::block(used.block.into());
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
        if self.holds_on(player, used, hotbar, off.as_ref()) {
            return Ok(());
        }
        if self.reaches(player, used.block) && self.use_claimed(player, used, off.as_ref()) {
            self.swing(player, Hand::Off);
        }
        Ok(())
    }
}
