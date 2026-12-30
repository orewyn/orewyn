//! Golems and the wither, built by a player or a dispenser.

use orewyn_shared::world::behaviour::Pos;

use super::react::Reactor;
use super::write::Editor;
use crate::kernel::combat::Difficulty;
use crate::kernel::entities::sizes::living_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Deed;

impl State {
    /// Does what the head `head` builds at `pos`; see `Builds::build`. A plugin that claims
    /// `build` of the head is asked first and may take its place. Returns whether either did
    /// anything. No wither is built in a peaceful world, and `player` builds nothing out
    /// of blocks that they may not change.
    pub(crate) fn build_with_head(
        &mut self,
        world: &str,
        pos: Pos,
        head: u32,
        player: Option<EntityId>,
    ) -> bool {
        if self.build_claimed(world, pos, head, player) {
            return true;
        }
        let peaceful = self.difficulty_of(world) == Difficulty::Peaceful;
        let Some(chunks) = self.chunks.get(world) else {
            return false;
        };
        let providers = &chunks.providers.blocks;
        let Some(reaction) = providers.iter().find_map(|p| p.build(chunks, pos, head)) else {
            return false;
        };
        let spawns = reaction.spawns.clone();
        let wither = spawns.iter().any(|s| s.0 == "wither");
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
        for spawn in &spawns {
            self.summoned_deeds(world, spawn.0, spawn.1.into());
        }
        true
    }

    /// Tells the advancements of the players near a creature that was just built, as far
    /// from it as vanilla looks.
    fn summoned_deeds(&mut self, world: &str, mob: &str, [x, y, z]: [f64; 3]) {
        let range = if mob == "wither" { 50.0 } else { 5.0 };
        let Some((width, height, _)) = living_size(mob) else {
            return;
        };
        let reach = f64::from(width) / 2.0 + range;
        let low = [x - reach, y - range, z - reach];
        let high = [x + reach, y + f64::from(height) + range, z + reach];
        for player in self.players_in(world, low, high) {
            self.deed(player, || Deed::Summoned(format!("minecraft:{mob}")));
        }
    }
}
