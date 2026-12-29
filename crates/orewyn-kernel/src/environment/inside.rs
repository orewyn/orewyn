//! Wither roses, which wither who is in them, and cauldrons, which lose a level when they
//! put a fire out.

use crate::model::{Difficulty, Effect, EffectChange, EffectInstance};
use orewyn_shared::world::behaviour::{BlockView as _, Pos};

use crate::kernel::blocks::write::Editor;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// How long the Wither of a rose lasts after the last tick in it.
const WITHER_TICKS: i32 = 40;

/// The Wither of a rose; `None` in a peaceful world.
fn of_a_rose(difficulty: Difficulty) -> Option<EffectInstance> {
    (difficulty != Difficulty::Peaceful)
        .then(|| EffectInstance::new(Effect::Wither, 0, WITHER_TICKS))
}

impl State {
    pub(super) fn wither_player(&mut self, player: EntityId) {
        let Some(world) = self.members.get(&player).cloned() else {
            return;
        };
        if let Some(effect) = of_a_rose(self.difficulty_of(&world)) {
            self.change_effect(player, EffectChange::Give(effect));
        }
    }

    pub(crate) fn wither_mob(&mut self, id: EntityId) {
        let Some(world) = self.entities.all.get(&id).map(|e| e.world().clone()) else {
            return;
        };
        if let Some(effect) = of_a_rose(self.difficulty_of(&world)) {
            self.give_mob_effect(id, effect);
        }
    }

    pub(super) fn lower_cauldron_of(&mut self, player: EntityId, pos: Pos) {
        if let Some(world) = self.members.get(&player).cloned() {
            self.lower_cauldron(&world, pos);
        }
    }

    /// Takes one level out of a cauldron. Powder snow melts to water, as in vanilla.
    pub(crate) fn lower_cauldron(&mut self, world: &str, pos: Pos) {
        let Some(cells) = self.chunks.get(world) else {
            return;
        };
        let (Some(registry), Some(state)) = (cells.registry(), cells.state(pos)) else {
            return;
        };
        let level = super::surroundings::Cells {
            chunks: cells,
            registry,
        }
        .level(state);
        let left = match level {
            Some(level @ 2..) => {
                let level = (level - 1).to_string();
                registry.state_id("minecraft:water_cauldron", &[("level", &level)])
            }
            _ => registry.state_id("minecraft:cauldron", &[]),
        };
        let (Some(left), Some(chunks)) = (left, self.chunks.get_mut(world)) else {
            return;
        };
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        Editor::new(chunks, changed).set(pos, left, true);
    }
}
