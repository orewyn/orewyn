//! Clicking a block for what its provider knows: doors, levers, cauldrons, cakes.

use crate::model::{BlockDeed, GameMode, UseOnBlock};
use orewyn_shared::world::behaviour::{BlockUse, BlockView, Click, Held, ItemEdit, Pos};
use orewyn_shared::world::ticks::Reaction;

use super::asked::{Source, Using};
use super::use_item::answer;
use super::{place, reach::EYES};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Asks the provider of the clicked block what a click does to it. Returns whether it
    /// answered. The caller has checked the reach and the sneaking.
    pub(super) fn click_block(
        &mut self,
        player: EntityId,
        clicked: &UseOnBlock,
        hotbar: u8,
    ) -> Result<bool, String> {
        if self.click_light(player, clicked.block, hotbar) {
            return Ok(true);
        }
        let item = self.hotbar_item(player, hotbar);
        let at = self
            .activity
            .positions
            .get(&player)
            .ok_or("the player is nowhere")?;
        let yaw = at.yaw;
        let eyes = [at.x, at.y + EYES, at.z];
        let pitch = at.pitch;
        let click = Click {
            yaw,
            face: place::side(clicked.face),
            height: clicked.cursor[1],
            head: item
                .as_deref()
                .is_some_and(|i| i.ends_with("_head") || i.ends_with("_skull")),
        };
        if self.use_live(player, clicked.block, click) {
            let held = self.inventory(player).hotbar(hotbar).cloned();
            self.block_deed(player, BlockDeed::Used, clicked.block, held.as_ref());
            return Ok(true);
        }
        let used = BlockUse {
            pos: clicked.block,
            face: place::side(clicked.face),
            cursor: clicked.cursor,
            item: item.as_deref(),
            eyes,
            yaw,
            pitch,
            facts: self.held_facts(player, hotbar),
            hungry: self.can_eat(player),
        };
        let Some((reaction, held)) = self.block_answer(player, &used)? else {
            return Ok(false);
        };
        let creative = self.game_mode(player) == GameMode::Creative;
        // Vanilla takes the dye off the stack itself, in creative mode too.
        let creative = creative && !matches!(held, Held::Edited(ItemEdit::Undye));
        let Some(stack) = self.inventory(player).hotbar(hotbar).cloned() else {
            // An empty hand takes and spends nothing.
            self.click_bare(player, clicked.block, hotbar, reaction, &held)?;
            return Ok(true);
        };
        let using = Using {
            hotbar,
            creative,
            held: stack,
            source: Source::Block(clicked.block),
            reaction,
            left: held,
        };
        self.use_or_hold(player, using)?;
        Ok(true)
    }

    /// What a click with an empty hand does.
    fn click_bare(
        &mut self,
        player: EntityId,
        pos: Pos,
        hotbar: u8,
        reaction: Reaction,
        held: &Held,
    ) -> Result<(), String> {
        let (spills, gives) = (reaction.spills.clone(), reaction.gives.clone());
        let eats = reaction.eats;
        self.react_now(player, reaction)?;
        self.hand_out(player, spills, gives, eats);
        self.count_cauldron(player, pos, None, held);
        self.used_deed(player, pos, hotbar, matches!(held, Held::Keep));
        self.block_deed(player, BlockDeed::Used, pos, None);
        Ok(())
    }

    /// Counts a plant that went into a flower pot.
    pub(super) fn count_potted(&mut self, player: EntityId, pos: Pos, held: &Held) {
        let world = self.members.get(&player);
        let chunks = world.and_then(|w| self.chunks.get(w));
        let block = chunks.and_then(|c| c.registry()?.block_name(c.state(pos)?));
        let potted = block.is_some_and(|name| name.starts_with("minecraft:potted_"));
        if potted && matches!(held, Held::UseOne) {
            self.interacted(player, "pot_flower");
        }
    }

    fn block_answer(
        &self,
        player: EntityId,
        used: &BlockUse<'_>,
    ) -> Result<Option<(Reaction, Held)>, String> {
        let Some(chunks) = self.members.get(&player).and_then(|w| self.chunks.get(w)) else {
            return Ok(None);
        };
        let Some(provider) = chunks.state(used.pos).and_then(|s| chunks.behaviour(s)) else {
            return Ok(None);
        };
        let mut random = self.use_random(chunks.seed(), used.eyes);
        answer(provider.use_block(chunks, used, &mut random))
    }
}
