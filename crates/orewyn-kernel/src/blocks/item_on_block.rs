//! What a held item does to a clicked block, once the block's own use took nothing.

use crate::model::UseOnBlock;
use crate::model::item::ItemStack;
use orewyn_shared::world::behaviour::{Placed, Placement, Pos};

use super::asked::{PLACE_BLOCK, Placing, USE_BUCKET};
use super::place::side;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// The item's own use on the block: the core's items, the providers, then placing.
    pub(super) fn item_on_block(
        &mut self,
        player: EntityId,
        used: &UseOnBlock,
        (hotbar, creative): (u8, bool),
        held: ItemStack,
    ) -> Result<(), String> {
        let sneaking = self.body(player).stance.sneaking;
        if self.use_item_on_block(player, used, hotbar, &held, creative)? {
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
