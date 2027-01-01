//! Placing blocks with the held item.

use crate::kernel::vibrations::centre;
use crate::model::BlockDeed;
use crate::model::item::ItemStack;
use crate::model::{Face, Hand, UseOnBlock};
use orewyn_shared::world::behaviour::{Held, Side};
use orewyn_shared::world::vibrations::Vibration;

use super::asked::{ITEM_ON_BLOCK, Placing};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

pub(crate) const fn side(face: Face) -> Side {
    match face {
        Face::Down => Side::Down,
        Face::Up => Side::Up,
        Face::North => Side::North,
        Face::South => Side::South,
        Face::West => Side::West,
        Face::East => Side::East,
    }
}

/// The side that a block property or a screen names.
pub(crate) fn side_named(name: &str) -> Option<Side> {
    Some(match name {
        "down" => Side::Down,
        "up" => Side::Up,
        "north" => Side::North,
        "south" => Side::South,
        "west" => Side::West,
        "east" => Side::East,
        _ => return None,
    })
}

/// [`side_named`] for a block that faces only sideways: nothing for `down` and `up`.
pub(crate) fn horizontal_side_named(name: &str) -> Option<Side> {
    side_named(name).filter(|side| !matches!(side, Side::Down | Side::Up))
}

impl State {
    /// A use of the held item on a block: opens the block's screen, or else places.
    pub(super) fn use_on_block(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
    ) -> Result<(), String> {
        // ponytail: the off hand only uses claimed blocks and places nothing. Upgrade path:
        // the rest of vanilla's off hand.
        if used.hand != Hand::Main {
            return self.use_off_hand(player, used, hotbar);
        }
        let held = self.inventory(player).hotbar(hotbar).cloned();
        let sneaking = self.body(player).stance.sneaking;
        within_block(used.cursor).and_then(|()| self.may_change_all(player, [used.block]))?;
        // As vanilla: the block still answers a click with an item on cooldown, which then
        // does nothing itself.
        let cooling = held.as_ref().is_some_and(|i| self.cooling(player, i));
        // As the use of an item, a hold starts also for a player who sneaks, and swings not.
        if !cooling && self.holds_on(player, used, hotbar, held.as_ref()) {
            return Ok(());
        }
        let opens = self.game_mode(player) != crate::model::GameMode::Spectator
            && !(sneaking && held.is_some());
        if opens
            && self.reaches(player, used.block)
            && (self.click_command_block(player, used.block)
                || self.use_claimed(player, used, hotbar, held.as_ref())
                || self.use_block(player, used, hotbar, held.as_ref())?)
        {
            self.swing(player, used.hand);
            return Ok(());
        }
        let tied = self.tie_to_fence(player, used.block, used.hand);
        let Some(held) = held.filter(|_| !tied) else {
            return Ok(());
        };
        if cooling {
            return Err("the item is on cooldown".to_owned());
        }
        let creative = self.may_build(player, used.block)?;
        if self.watched(ITEM_ON_BLOCK) {
            let block = self
                .block_name_at(player, used.block)
                .ok_or("the chunk is not loaded")?;
            if self.watched_for(ITEM_ON_BLOCK, &held.kind.name, &block) {
                return self.hold_item_on_block(player, used, (hotbar, creative), (held, block));
            }
        }
        self.item_on_block(player, used, (hotbar, creative), held)
    }

    /// Puts the blocks in the world and takes the item.
    pub(super) fn place_blocks(
        &mut self,
        player: EntityId,
        placing: &Placing,
    ) -> Result<(), String> {
        let Placing {
            hotbar,
            creative,
            held,
            states,
        } = placing;
        self.put(player, states)?;
        self.used(player, &held.kind.name);
        if let Some(&(pos, state)) = states.first() {
            self.fill_placed(player, pos, state, held);
            self.open_placed_sign(player, pos);
            self.block_deed(player, BlockDeed::Placed, pos, Some(held));
            if let Some(world) = self.members.get(&player).cloned() {
                let at = centre(pos);
                self.vibrate(&world, Vibration::BlockPlace, at, Some(player), &[pos]);
                self.build_with_head(&world, pos, state, Some(player));
            }
        }
        self.swing(player, Hand::Main);
        if !creative {
            self.spend(player, *hotbar, placing_costs(&held.kind.name));
        }
        Ok(())
    }

    /// A click that the block answers: a campfire, a jukebox, a lectern, a sign, a screen or its own behaviour.
    fn use_block(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
        held: Option<&ItemStack>,
    ) -> Result<bool, String> {
        if self.use_anchor(player, used.block) {
            self.block_deed(player, BlockDeed::UsedWithoutItem, used.block, held);
        } else if self.use_display(player, used, side(used.face), hotbar)
            || self.use_campfire(player, used.block, hotbar)
        {
            self.block_deed(player, BlockDeed::ItemUsedOn, used.block, held);
        } else if let Some(deed) = self.use_jukebox(player, used.block, hotbar) {
            self.block_deed(player, deed, used.block, held);
        } else if let Some(deed) = self.use_lectern(player, used.block, (used.hand, hotbar)) {
            self.block_deed(player, deed, used.block, held);
        } else if let Some(deed) = self.use_sign(player, used, hotbar) {
            self.block_deed(player, deed, used.block, held);
        } else if self.open_container(player, used.block) {
            self.block_deed(player, BlockDeed::UsedWithoutItem, used.block, held);
        } else {
            // It records its own deeds: a use that waits for a plugin has none yet.
            return self.click_block(player, used, hotbar);
        }
        self.block_deed(player, BlockDeed::Used, used.block, held);
        Ok(true)
    }
}

/// What placing with `item` costs in survival mode. Powder snow leaves its bucket, as vanilla does.
fn placing_costs(item: &str) -> Held {
    match item {
        "minecraft:powder_snow_bucket" => Held::Becomes("minecraft:bucket".to_owned()),
        _ => Held::UseOne,
    }
}

/// As vanilla: a client cannot point outside the block that it clicked. NaN is outside too.
pub(crate) fn within_block(cursor: [f32; 3]) -> Result<(), String> {
    let within = cursor.iter().all(|c| (c - 0.5).abs() < 1.000_000_1);
    within
        .then_some(())
        .ok_or_else(|| "the click is outside the block".to_owned())
}
