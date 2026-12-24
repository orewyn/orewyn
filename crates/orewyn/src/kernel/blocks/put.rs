//! Writing the blocks of a placement, where there is room for them.

use orewyn_shared::world::behaviour::{BlockView, Effect, Pos};

use super::effects::Cue;
use super::write::Editor;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Half the width and the height of a standing player.
const HALF_WIDTH: f64 = 0.3;
const HEIGHT: f64 = 1.8;

impl State {
    /// Whether the blocks are in the loaded world and no player stands where one goes.
    pub(super) fn room_for(&self, player: EntityId, states: &[(Pos, u32)]) -> Result<(), String> {
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let chunks = self.chunks.get(world).ok_or("this world has no blocks")?;
        for (pos, state) in states {
            chunks.state(*pos).ok_or("outside the loaded world")?;
            let full = chunks.traits(*state).is_some_and(|t| t.full_cube);
            if full && self.parts.inside(&self.members, world, *pos) {
                return Err("a player is in the way".to_owned());
            }
        }
        Ok(())
    }

    pub(super) fn put(&mut self, player: EntityId, states: &[(Pos, u32)]) -> Result<(), String> {
        self.room_for(player, states)?;
        let world = self.members.get(&player).ok_or("the player is nowhere")?;
        let chunks = self
            .chunks
            .get_mut(world)
            .ok_or("this world has no blocks")?;
        let changed = self.blocks.changed.entry(world.clone()).or_default();
        let mut editor = Editor::new(chunks, changed);
        for &(pos, mut state) in states {
            editor.live(state, |live, level| {
                state = live.placement_state(level, pos, state);
            });
            editor.set(pos, state, true);
            editor.live(state, |live, level| live.placed_by(level, pos));
        }
        // The first block is the one that the player placed; the placer's client has played it.
        if let Some(&(pos, state)) = states.first() {
            let sound = editor.chunks.behaviour(state);
            if let Some(sound) = sound.and_then(|p| p.place_sound(state)) {
                let cue = Cue::new(pos, Effect::Sound(sound)).except(Some(player));
                editor.changed.cues.push(cue);
            }
        }
        Ok(())
    }
}

impl crate::kernel::partition::Partitions {
    /// Whether a player of the world stands in the block at `pos`.
    ///
    /// `ponytail:` the whole cube and a standing player. Upgrade path: the collision shapes of
    /// 0.2.0.
    pub(crate) fn inside(
        &self,
        members: &std::collections::BTreeMap<EntityId, String>,
        world: &str,
        [x, y, z]: Pos,
    ) -> bool {
        let overlaps = |low: f64, high: f64, block: i32| {
            let block = f64::from(block);
            low < block + 1.0 && high > block
        };
        self.positions.iter().any(|(e, p)| {
            members.get(e).is_some_and(|w| w == world)
                && overlaps(p.x - HALF_WIDTH, p.x + HALF_WIDTH, x)
                && overlaps(p.y, p.y + HEIGHT, y)
                && overlaps(p.z - HALF_WIDTH, p.z + HALF_WIDTH, z)
        })
    }
}
