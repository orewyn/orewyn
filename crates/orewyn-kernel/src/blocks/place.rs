//! Placing blocks with the held item.

use crate::kernel::vibrations::centre;
use crate::model::BlockDeed;
use crate::model::item::ItemStack;
use crate::model::{Face, Hand, UseOnBlock};
use orewyn_shared::world::behaviour::{Held, Placed, Placement, Pos, Side};
use orewyn_shared::world::vibrations::Vibration;

use super::asked::{PLACE_BLOCK, Placing, USE_BUCKET};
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
        // As the use of an item, a hold starts also for a player who sneaks, and swings not.
        if self.holds_on(player, used, hotbar, held.as_ref()) {
            return Ok(());
        }
        let opens = self.game_mode(player) != crate::model::GameMode::Spectator
            && !(sneaking && held.is_some());
        if opens
            && self.reaches(player, used.block)
            && (self.click_command_block(player, used.block)
                || self.use_claimed(player, used, held.as_ref())
                || self.use_block(player, used, hotbar, held.as_ref())?)
        {
            self.swing(player, used.hand);
            return Ok(());
        }
        let tied = self.tie_to_fence(player, used.block, used.hand);
        let Some(held) = held.filter(|_| !tied) else {
            return Ok(());
        };
        let creative = self.may_build(player, used.block)?;
        if self.cart_from_hand(player, used, hotbar, &held, creative) {
            return Ok(());
        }
        if self.egg_on_block(player, used, hotbar, &held, creative)?
            || self.light_on_block(player, used, hotbar, &held, creative)
            || self.bind_compass(player, used.block, hotbar, &held, creative)
        {
            return Ok(());
        }
        let at = self
            .activity
            .positions
            .get(&player)
            .ok_or("the player is nowhere")?;
        let (yaw, pitch) = (at.yaw, at.pitch);
        let clicked = Some((used.block, used.face, used.cursor));
        if self.use_held(player, hotbar, clicked, (yaw, pitch))? {
            self.swing(player, used.hand);
            return Ok(());
        }
        if self.place_entity(player, used, hotbar, &held.kind.name, creative)? {
            return Ok(());
        }
        let placement = Placement {
            item: &held.kind.name,
            against: used.block,
            face: side(used.face),
            cursor: used.cursor,
            yaw,
            pitch,
            sneaking,
        };
        let mut states = self.placed_states(player, &placement)?;
        if let Some((_, state)) = states.first_mut() {
            *state = self.with_kept_state(player, *state, &held);
        }
        if states.is_empty() {
            return Ok(());
        }
        let placed: Vec<u32> = states.iter().map(|(_, s)| *s).collect();
        self.may_use_game_master(player, &placed, None)?;
        self.may_change_all(player, states.iter().map(|(p, _)| *p))?;
        self.room_for(player, &states)?;
        let placing = Placing {
            hotbar,
            creative,
            held,
            states,
        };
        // Powder snow is poured, so it is a use of a bucket and not a placed block.
        let poured = placing.held.kind.name == "minecraft:powder_snow_bucket";
        let event = if poured { USE_BUCKET } else { PLACE_BLOCK };
        if self.watched(event) {
            return self.hold_place(player, used.block, placing);
        }
        self.place_blocks(player, &placing)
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
        let fuels = held.is_some_and(|i| i.kind.name == "minecraft:glowstone");
        if self.use_bed(player, used.block) {
            self.block_deed(player, BlockDeed::UsedWithoutItem, used.block, held);
        } else if self.use_anchor(player, used.block, hotbar) {
            let deed = if fuels {
                BlockDeed::ItemUsedOn
            } else {
                BlockDeed::UsedWithoutItem
            };
            self.block_deed(player, deed, used.block, held);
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

    /// Asks the providers in turn what the item places.
    fn placed_states(
        &self,
        player: EntityId,
        placement: &Placement<'_>,
    ) -> Result<Vec<(Pos, u32)>, String> {
        let chunks = self
            .members
            .get(&player)
            .and_then(|w| self.chunks.get(w))
            .ok_or("this world has no blocks")?;
        for provider in &chunks.providers.blocks {
            match provider.place(chunks, placement) {
                Placed::NotMine => {}
                Placed::Refused => return Err("the block cannot go there".to_owned()),
                Placed::Blocks(states) => return Ok(states),
            }
        }
        // An item that places no block does nothing here.
        Ok(Vec::new())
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
