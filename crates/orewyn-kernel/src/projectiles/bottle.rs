//! What a bottle o' enchanting does where it breaks, as vanilla's `ThrownExperienceBottle`.

use orewyn_shared::world::behaviour::{Effect as Cued, Pos};
use orewyn_shared::world::ticks::TickRandom;

use super::{Hit, Shot};
use crate::kernel::blocks::effects::Cue;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The level events of the splash and of its sound, and the colour of water.
const SPLASH: i32 = 2002;
const SPLASH_SOUND: i32 = 1053;
const COLOR: i32 = -13_083_194;
/// Keeps the random source of the points apart from those of the ticks.
const SALT: u64 = 0x00B0_771E;

impl State {
    /// Breaks the bottle `id` at `hit`: a splash, and 3 to 11 points of experience that leave
    /// the face it hit, or go back the way it came from an entity.
    pub(super) fn break_bottle(&mut self, id: EntityId, shot: &Shot, hit: Hit) {
        let Some(world) = self.entities.all.get(&id).map(|e| e.world().clone()) else {
            return;
        };
        let velocity = shot.flight.velocity;
        let (at, direction) = match hit {
            Hit::Block(struck) => {
                let face = struck.before(velocity);
                let normal = [0, 1, 2].map(|a| f64::from(face[a] - struck.block[a]));
                (struck.point, normal)
            }
            Hit::Entity(_) => (shot.flight.position, velocity.map(|v| -v)),
        };
        #[expect(clippy::cast_possible_truncation, reason = "a block coordinate")]
        let pos: Pos = shot.flight.position.map(|v| v.floor() as i32);
        let splash = |event, data| Cue::new(pos, Cued::Level { event, data });
        self.play(&world, vec![splash(SPLASH, COLOR), splash(SPLASH_SOUND, 0)]);
        let mut random = TickRandom::new(&[self.tick, SALT, id.0]);
        let mut below_five = || u32::try_from(random.next_u64() % 5).unwrap_or_default();
        let points = 3 + below_five() + below_five();
        self.award_experience_toward(&world, at, direction, points);
        self.remove_entity(id);
    }
}
