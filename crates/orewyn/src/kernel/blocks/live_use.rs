//! What players do to the blocks that change the world themselves: use and hit them.

use orewyn_shared::world::behaviour::{BlockView, Click, Pos};

use super::write::Editor;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;

impl State {
    /// Uses a block that changes the world itself, such as a lever or a repeater. Returns
    /// whether it did anything.
    pub(super) fn use_live(&mut self, player: EntityId, pos: Pos, click: Click) -> bool {
        let adventures = self.game_mode(player) == GameMode::Adventure;
        let Some(world) = self.members.get(&player) else {
            return false;
        };
        let Some(chunks) = self.chunks.get_mut(world) else {
            return false;
        };
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        let mut editor = Editor::new(chunks, changed);
        editor.actor = Some(player);
        let Some(state) = editor.chunks.state(pos) else {
            return false;
        };
        // Vanilla lets only a player who may build invert a detector.
        let registry = editor.chunks.registry();
        let name = registry.and_then(|r| r.block_name(state));
        if adventures && name == Some(super::takes_up::DETECTOR) {
            return false;
        }
        let mut used = false;
        editor.live(state, |live, level| {
            used = live.use_block(level, pos, click);
        });
        if used {
            self.count_block(player, state, "tune_noteblock", "bell_ring");
        }
        used
    }

    /// Counts vanilla's statistic of a note block or a bell that a player acted on.
    pub(super) fn count_block(&mut self, player: EntityId, state: u32, note: &str, bell: &str) {
        let world = self.members.get(&player);
        let chunks = world.and_then(|w| self.chunks.get(w));
        let name = chunks.and_then(|c| c.registry()?.block_name(state).map(str::to_owned));
        let key = match name.as_deref() {
            Some("minecraft:note_block") => note,
            Some("minecraft:bell") => bell,
            _ => return,
        };
        if !key.is_empty() {
            self.custom(player, &format!("minecraft:{key}"), 1);
        }
    }

    /// Hits a block that answers to it, as the start of a survival dig does.
    pub(super) fn attack_block(&mut self, player: EntityId, pos: Pos) {
        let Some(world) = self.members.get(&player) else {
            return;
        };
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        let mut editor = Editor::new(chunks, changed);
        editor.actor = Some(player);
        if let Some(state) = editor.chunks.state(pos) {
            editor.live(state, |live, level| live.attack(level, pos));
            self.count_block(player, state, "play_noteblock", "");
            self.punch(player, pos);
        }
    }

    /// Lets the block answer a punch with a jump.
    fn punch(&mut self, player: EntityId, pos: Pos) {
        let world = self.members.get(&player);
        let Some(chunks) = world.and_then(|w| self.chunks.get(w)) else {
            return;
        };
        let Some(provider) = chunks.state(pos).and_then(|s| chunks.behaviour(s)) else {
            return;
        };
        let at = self.activity.positions.get(&player);
        let eyes = at.map_or([0.0; 3], |a| [a.x, a.y, a.z]);
        let mut random = self.use_random(chunks.seed(), eyes);
        if let Some(reaction) = provider.punched(chunks, pos, &mut random)
            && let Err(why) = self.react_now(player, reaction)
        {
            tracing::debug!(exception.message = %why, "a punched block stays");
        }
    }

    /// Tells the block under a player who is on the ground that it is stepped on, unless the
    /// player sneaks or spectates.
    ///
    /// `ponytail:` players only. Upgrade path: the movement of the other entities.
    pub(crate) fn step_on_block(&mut self, player: EntityId) {
        let spectates = self.game_mode(player) == GameMode::Spectator;
        if spectates || self.body(player).stance.sneaking || self.deaths.is_dead(player) {
            return;
        }
        let Some(at) = self.activity.positions.get(&player) else {
            return;
        };
        // Vanilla's `getOnPosLegacy`: the block 0.2 below the feet.
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let pos = [at.x, at.y - 0.2, at.z].map(|v| v.floor() as i32);
        let Some(world) = self.members.get(&player) else {
            return;
        };
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        let mut editor = Editor::new(chunks, changed);
        editor.actor = Some(player);
        if let Some(state) = editor.chunks.state(pos) {
            editor.live(state, |live, level| live.step_on(level, pos));
        }
    }
}
