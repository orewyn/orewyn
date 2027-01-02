//! The clicks and hits that reach the plugin that claims a block.

/// Where and with which hand a player clicked a claimed block.
#[derive(Debug, Clone, Copy)]
pub struct ClickAt {
    /// The side (down, up, north, south, west, east).
    pub face: u8,
    /// Where on the block, from 0 to 1 on each axis.
    pub cursor: [f32; 3],
    /// Whether with the off hand.
    pub off_hand: bool,
}

use orewyn_contracts::BlockHook;
use orewyn_shared::world::behaviour::{Held, Pos};

use crate::kernel::blocks::place::{side, within_block};
use crate::kernel::inventory::OFF_HAND;
use crate::kernel::slot::port::{Ask, Done};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::ItemStack;
use crate::model::{BlockDeed, GameMode, Hand, UseOnBlock};

impl State {
    /// A player right-clicks a block with `held` in the hand that used it. Returns whether
    /// the plugin that claims the block took the use, and takes what it said the use costs.
    pub(crate) fn use_claimed(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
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
        let click = ClickAt {
            face: side(used.face) as u8,
            cursor: used.cursor,
            off_hand: used.hand == Hand::Off,
        };
        let item = held.map_or("", |h| h.kind.name.as_str());
        let ask = Ask::Use {
            at,
            player: self.handles.ensure(player),
            click,
            item: item.to_owned(),
        };
        let taken = self.lend(&world, owner, ask);
        self.run_claimed();
        let Some(Done::Used(Some(cost))) = taken else {
            return false;
        };
        self.pay_use(player, used, hotbar, held, cost);
        true
    }

    /// A player hits the block at `pos`. Returns whether a plugin claims its hit, so that the
    /// core keeps its own rule for it to itself.
    pub(crate) fn hit_claimed(&mut self, player: EntityId, pos: Pos) -> bool {
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        let Some(owner) = self.station(&world, pos, BlockHook::Hit) else {
            return false;
        };
        let at = orewyn_shared::world::packed::block(pos.into());
        let player = self.handles.ensure(player);
        self.lend(&world, owner, Ask::Hit { at, player });
        self.run_claimed();
        true
    }

    /// Counts a use that a plugin took and takes its cost, as for the core's own use of a
    /// block: an item that the block left as it was is not used.
    fn pay_use(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
        held: Option<&ItemStack>,
        cost: Held,
    ) {
        let kept = held.is_none() || matches!(cost, Held::Keep);
        let how = if kept {
            BlockDeed::UsedWithoutItem
        } else {
            BlockDeed::ItemUsedOn
        };
        self.block_deed(player, how, used.block, held);
        self.block_deed(player, BlockDeed::Used, used.block, held);
        let Some(held) = held.filter(|_| !kept) else {
            return;
        };
        self.used(player, &held.kind.name);
        if self.game_mode(player) != GameMode::Creative {
            self.spend_hand(player, used.hand, hotbar, cost);
        }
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
        if self.reaches(player, used.block) && self.use_claimed(player, used, hotbar, off.as_ref())
        {
            self.swing(player, Hand::Off);
        }
        Ok(())
    }
}
