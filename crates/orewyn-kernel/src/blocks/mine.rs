//! What a finished dig does: the block goes, unless a plugin decides on it first.

use crate::kernel::vibrations::centre;
use orewyn_shared::world::behaviour::{BREAK, BlockView, Effect, Pos, Traits};
use orewyn_shared::world::vibrations::Vibration;

use super::asked::{BREAK_BLOCK, Mined};
use super::effects::Cue;
use super::write::Editor;
use crate::kernel::hunger::Exertion;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    pub(super) fn break_in_creative(&mut self, player: EntityId, pos: Pos) -> Result<(), String> {
        if self.watched(BREAK_BLOCK) {
            return self.hold_break(player, pos, None);
        }
        self.break_block(player, pos, false, false)
    }

    /// Breaks a block in survival mode, at once unless a plugin decides on it.
    pub(super) fn break_with_tool(
        &mut self,
        player: EntityId,
        pos: Pos,
        traits: Traits,
    ) -> Result<(), String> {
        // Vanilla decides the drops with the tool as it was before the block wore it.
        let harvests = !traits.needs_tool || self.mining(player, pos).1;
        let mined = Mined {
            harvests,
            hardness: traits.hardness,
        };
        if self.watched(BREAK_BLOCK) {
            return self.hold_break(player, pos, Some(mined));
        }
        let block = self.block_name_at(player, pos);
        // Rolled before the block goes and the tool wears.
        let gives = harvests.then(|| self.experience_at(player, pos)).flatten();
        self.break_block(player, pos, harvests, harvests)?;
        if let Some((world, points)) = gives {
            self.drop_experience(&world, pos, points);
        }
        let selected = self.inventory(player).selected;
        self.after_mining(player, block.as_deref(), mined, selected);
        Ok(())
    }

    /// The world of `player`, and what the block at `pos` in it gives them.
    pub(super) fn experience_at(&mut self, player: EntityId, pos: Pos) -> Option<(String, u32)> {
        let world = self.members.get(&player)?.clone();
        let state = self.chunks.get(&world)?.state(pos)?;
        let points = self.block_experience(&world, pos, state, Some((player, true)));
        Some((world, points))
    }

    /// What breaking a block costs a survival player: statistics, food and the tool's
    /// durability.
    pub(super) fn after_mining(
        &mut self,
        player: EntityId,
        block: Option<&str>,
        mined: Mined,
        slot: u8,
    ) {
        self.count_mining(player, block, mined.harvests);
        if mined.harvests {
            self.exhaust(player, Exertion::Mine, 0.005);
        }
        if mined.hardness == 0.0 {
            return;
        }
        let held = self.inventory(player).hotbar(slot);
        let cost = held
            .and_then(|h| h.kind.tool.as_ref())
            .map_or(0, |t| t.damage_per_block);
        if cost == 0 || held.is_none_or(|h| h.kind.max_damage == 0) {
            return;
        }
        self.wear_held(player, slot, cost);
        self.show_window(player);
    }

    /// Breaks a block for a player. `drops` is whether it drops its loot, and `destroys`
    /// whether vanilla harvests it, which a plugin that decides the drops does not change.
    /// Both are false in creative.
    pub(super) fn break_block(
        &mut self,
        player: EntityId,
        pos: Pos,
        drops: bool,
        destroys: bool,
    ) -> Result<(), String> {
        self.may_use_game_master(player, &[], Some(pos))?;
        let creative = self.game_mode(player) == crate::model::GameMode::Creative;
        if let Some(world) = self.members.get(&player).cloned() {
            self.crack_pot(player, &world, pos);
            self.empty_container(&world, pos, creative);
        }
        let silk = self.holds_silk_touch(player);
        let held = self.inventories.players.get(&player).and_then(|i| i.held());
        let sheared = held.is_some_and(|h| h.kind.name == "minecraft:shears");
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let chunks = self
            .chunks
            .get_mut(world)
            .ok_or("this world has no blocks")?;
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        let mut editor = Editor::new(chunks, changed);
        let state = editor.chunks.state(pos).ok_or("the chunk is not loaded")?;
        let left = editor.left_by_player(pos, state, destroys, silk);
        let cracked = destroys && editor.is_turtle_egg(state);
        if !creative {
            editor.prime_unstable(pos, state, player);
        }
        editor.live(state, |live, level| {
            live.will_destroy(level, pos, sheared, !creative);
        });
        let before = editor.changed.cues.len();
        let broken_before = editor.changed.broken.len();
        editor.set(pos, left, true);
        // The other half of a door or a bed breaks with it; the digger's client has both.
        let block = |s: u32| editor.chunks.registry().and_then(|r| r.block_name(s));
        let broken = block(state);
        for cue in editor.changed.cues.iter_mut().skip(before) {
            if let Effect::Level { event: BREAK, data } = cue.effect
                && u32::try_from(data).ok().and_then(block) == broken
            {
                cue.except = Some(player);
            }
        }
        // Without a harvest the other half drops nothing either.
        if !drops {
            let others = editor.changed.broken.split_off(broken_before);
            let others = others.into_iter().filter(|(_, s)| block(*s) != broken);
            let others: Vec<_> = others.collect();
            editor.changed.broken.extend(others);
        }
        // The digger's client has broken the block itself.
        if let Some(effect) = Effect::broken(state) {
            let cue = Cue::new(pos, effect).except(Some(player));
            editor.changed.cues.push(cue);
        }
        // Vanilla shows the egg that it takes to the digger too.
        if cracked
            && editor.is_turtle_egg(left)
            && let Some(effect) = Effect::broken(state)
        {
            editor.changed.cues.push(Cue::new(pos, effect));
        }
        let world = world.clone();
        // The block is gone, so what it was decides whether it is heard.
        if !self.vibrations.quiet(&world) && !self.dampens(&world, state) {
            let at = centre(pos);
            self.vibrate(&world, Vibration::BlockDestroy, at, Some(player), &[]);
        }
        if cracked {
            self.hear_egg_break(&world, pos);
        }
        if drops {
            self.drop_block(&world, pos, state, Some(player), None);
        }
        Ok(())
    }
}
