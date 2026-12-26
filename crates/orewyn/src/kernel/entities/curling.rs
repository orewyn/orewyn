//! What clients see and hear of an armadillo that rolls up, as `Armadillo` of 26.4.1.

use orewyn_shared::world::game_rules::MOB_DROPS;
use orewyn_shared::world::mobs::Curl;

use super::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{MetadataValue, SoundCategory};

/// The metadata index of the state of an armadillo, and the states.
const STATE: u8 = 18;
const IDLE: u8 = 0;
const ROLLING: u8 = 1;
const SCARED: u8 = 2;
const UNROLLING: u8 = 3;
/// The entity event of a peek.
const PEEK: i8 = 64;

impl Entity {
    /// Whether it is rolled up, or on the way there or back.
    pub(crate) fn is_curled(&self) -> bool {
        let state = self.metadata.iter().find(|(i, _)| *i == STATE);
        matches!(state, Some((_, MetadataValue::ArmadilloState(s))) if *s != IDLE)
    }
}

impl State {
    /// What is left of a hit of `amount` on `id`: a rolled up armadillo takes less, as
    /// `Armadillo.hurtServer`.
    pub(super) fn past_shell(&self, id: EntityId, amount: f32) -> f32 {
        if self.entities.all.get(&id).is_some_and(Entity::is_curled) {
            ((amount - 1.0) / 2.0).max(0.0)
        } else {
            amount
        }
    }

    /// Shows a step that an armadillo takes with its shell.
    pub(super) fn curl(&mut self, id: EntityId, step: Curl) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let rolling = (STATE, MetadataValue::ArmadilloState(ROLLING));
        let was_rolling = e.metadata.contains(&rolling);
        let (state, sound) = match step {
            Curl::Rolls => (Some(ROLLING), Some("roll")),
            Curl::Hides => {
                let lands = was_rolling && e.on_ground;
                (Some(SCARED), lands.then_some("land"))
            }
            Curl::Peeks => (None, None),
            Curl::Unrolls => (Some(UNROLLING), Some("unroll_start")),
            Curl::Stands => (Some(IDLE), Some("unroll_finish")),
        };
        if let Some(state) = state {
            e.describe(vec![(STATE, MetadataValue::ArmadilloState(state))]);
        }
        if step == Curl::Rolls {
            e.life.love = 0;
        }
        let (world, at) = (e.world().clone(), e.position);
        if step == Curl::Peeks {
            self.tracking.status(world.clone(), id, PEEK);
        }
        if let Some(sound) = sound {
            let name = format!("entity.armadillo.{sound}");
            let neutral = SoundCategory::Neutral;
            self.sound_near(&world, at, &name, neutral, (1.0, 1.0));
        }
    }
}

impl State {
    /// An armadillo drops a scute on its own, as `Armadillo.customServerAiStep`.
    pub(super) fn shed_scute(&mut self, world: &str, at: [f64; 3]) {
        if !self.rules_of(world).bool(MOB_DROPS) {
            return;
        }
        self.drop_off(world, at, 0.0, "minecraft:armadillo_scute");
        let neutral = SoundCategory::Neutral;
        self.sound_near(
            world,
            at,
            "entity.armadillo.scute_drop",
            neutral,
            (1.0, 1.0),
        );
    }
}
