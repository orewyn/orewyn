//! Golems and the wither, built by a player or a dispenser.

use orewyn_shared::world::behaviour::Pos;

use super::react::Reactor;
use super::write::Editor;
use crate::kernel::combat::Difficulty;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// Does what the head `head` builds at `pos`; see `Builds::build`. Returns whether it
    /// did anything. No wither is built in a peaceful world, and `player` builds nothing out
    /// of blocks that they may not change.
    pub(crate) fn build_with_head(
        &mut self,
        world: &str,
        pos: Pos,
        head: u32,
        player: Option<EntityId>,
    ) -> bool {
        let peaceful = self.difficulty_of(world) == Difficulty::Peaceful;
        let Some(chunks) = self.chunks.get(world) else {
            return false;
        };
        let providers = &chunks.providers.blocks;
        let Some(reaction) = providers.iter().find_map(|p| p.build(chunks, pos, head)) else {
            return false;
        };
        let wither = reaction.spawns.iter().any(|s| s.0 == "wither");
        let kept_out = player.is_some_and(|player| {
            let blocks: Vec<Pos> = reaction.blocks.iter().map(|b| b.0).collect();
            self.may_change_all(player, blocks.iter().copied()).is_err()
        });
        if (peaceful && wither) || kept_out {
            return false;
        }
        let watched = self.watched_changes();
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let Some(chunks) = self.chunks.get_mut(world) else {
            return false;
        };
        Reactor {
            editor: Editor::new(chunks, changed),
            world,
            actor: None,
            watched,
            deferred: &mut self.blocks.deferred,
        }
        .react(reaction);
        true
    }
}
