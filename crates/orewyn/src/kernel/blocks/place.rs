//! Placing blocks with the held item.

use crate::model::BlockDeed;
use crate::model::item::ItemStack;
use crate::model::statistics::StatType;
use crate::model::{Face, Hand, UseOnBlock};
use orewyn_shared::world::CartKind;
use orewyn_shared::world::behaviour::{Held, Placed, Placement, Pos, Side};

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

impl State {
    /// A use of the held item on a block: opens the block's screen, or else places.
    pub(super) fn use_on_block(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
    ) -> Result<(), String> {
        // ponytail: only the main hand places. Upgrade path: the off hand.
        if used.hand != Hand::Main {
            return Ok(());
        }
        let held = self
            .inventory(player)
            .own
            .get(36 + usize::from(hotbar))
            .and_then(Clone::clone);
        let sneaking = self.body(player).stance.sneaking;
        within_block(used.cursor).and_then(|()| self.may_change_all(player, [used.block]))?;
        let opens = self.game_mode(player) != crate::model::GameMode::Spectator
            && !(sneaking && held.is_some());
        if opens
            && self.reaches(player, used.block)
            && self.use_first(player, used, hotbar, held.as_ref())?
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
        if self.egg_on_spawner(player, used, hotbar, &held, creative)?
            || self.light_on_block(player, used, hotbar, &held, creative)
            || self.bind_compass(player, used.block, hotbar, &held, creative)
        {
            return Ok(());
        }
        let at = self
            .parts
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

    /// The use of a clicked block, by the plugin that claims it before the core.
    fn use_first(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
        held: Option<&ItemStack>,
    ) -> Result<bool, String> {
        let item = held.map_or("", |h| h.kind.name.as_str());
        if self.use_claimed(player, used.block, side(used.face) as u8, item) {
            return Ok(true);
        }
        self.use_block(player, used, hotbar, held)
    }

    /// Places the minecart that the held item stands for. Returns whether it is one.
    fn cart_from_hand(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        hotbar: u8,
        held: &ItemStack,
        creative: bool,
    ) -> bool {
        let Some(cart) = CartKind::of(&held.kind.name) else {
            return false;
        };
        if self.place_cart(player, used.block, cart) {
            self.used_cart(player, hotbar, &held.kind.name, creative);
            self.swing(player, used.hand);
        }
        true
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
        self.count(player, StatType::Used, &held.kind.name, 1);
        if let Some(&(pos, state)) = states.first() {
            self.fill_placed(player, pos, state, held);
            self.open_placed_sign(player, pos);
            self.block_deed(player, BlockDeed::Placed, pos, Some(held));
            if let Some(world) = self.members.get(&player).cloned() {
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

/// What placing with `item` costs in survival mode. Powder snow leaves its bucket, as vanilla's
/// `SolidBucketItem` does.
fn placing_costs(item: &str) -> Held {
    match item {
        "minecraft:powder_snow_bucket" => Held::Becomes("minecraft:bucket".to_owned()),
        _ => Held::UseOne,
    }
}

/// As vanilla: a client cannot point outside the block that it clicked. NaN is outside too.
fn within_block(cursor: [f32; 3]) -> Result<(), String> {
    let within = cursor.iter().all(|c| (c - 0.5).abs() < 1.000_000_1);
    within
        .then_some(())
        .ok_or_else(|| "the click is outside the block".to_owned())
}
