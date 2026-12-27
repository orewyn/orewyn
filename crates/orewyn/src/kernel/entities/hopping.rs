//! The hop of a rabbit and the jump of a slime or magma cube: how high it jumps, and what a
//! client sees and hears of it.

use crate::kernel::entities::Cube;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::SoundCategory;

/// The entity event that starts the hop animation.
const HOP: i8 = 1;
/// The pitch of the sound, which vanilla draws from around this.
const PITCH: f32 = 0.8;

impl State {
    /// `id` jumps with the strength `power` in this tick.
    pub(super) fn hop(&mut self, id: EntityId, power: f32) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        if let Some(cube) = Cube::of(e) {
            let (world, at) = (e.world().clone(), e.position);
            let sound = match (cube.magma, cube.size) {
                (true, _) => "entity.magma_cube.jump",
                (false, 1) => "entity.slime.jump_small",
                (false, _) => "entity.slime.jump",
            };
            let volume = 0.4 * f32::from(cube.size);
            let hostile = SoundCategory::Hostile;
            return self.sound_near(&world, at, sound, hostile, (volume, PITCH));
        }
        if let Some(body) = &mut e.living {
            body.build.jump = power;
        }
        let (world, at) = (e.world().clone(), e.position);
        self.tracking.status(world.clone(), id, HOP);
        let neutral = SoundCategory::Neutral;
        self.sound_near(&world, at, "entity.rabbit.jump", neutral, (1.0, PITCH));
    }
}
