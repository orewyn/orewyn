//! What sets goats apart from other animals: some scream, and some have lost a horn, as
//! `Goat` of 26.4.1.

use orewyn_shared::world::ticks::TickRandom;

use super::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{MetadataValue, SoundCategory};

/// The metadata indexes of a goat's scream and horns.
const SCREAMING: u8 = 18;
const LEFT_HORN: u8 = 19;
const RIGHT_HORN: u8 = 20;
/// The chance that a new goat screams, and that a new adult lacks a horn, in a thousand.
const SCREAMS: u32 = 20;
const UNIHORN: u32 = 100;
const SALT: u64 = 0x676f_6174;
/// The blocks of damage that a goat takes off a fall.
pub(super) const FALL_REDUCTION: f32 = 10.0;

impl Entity {
    fn is_goat(&self) -> bool {
        self.kind.info().is_some_and(|k| k.name == "goat")
    }

    pub(super) fn screams(&self) -> bool {
        let scream = (SCREAMING, MetadataValue::Bool(true));
        self.is_goat() && self.metadata.contains(&scream)
    }

    /// Gives a goat that is new to the world its voice and horns.
    pub(super) fn new_goat(&mut self, random: &mut TickRandom) {
        if !self.is_goat() {
            return;
        }
        if random.next_below(1000) < SCREAMS {
            self.describe(vec![(SCREAMING, MetadataValue::Bool(true))]);
        }
        if random.next_below(1000) < UNIHORN {
            let horn = if random.next_below(2) == 0 {
                LEFT_HORN
            } else {
                RIGHT_HORN
            };
            self.describe(vec![(horn, MetadataValue::Bool(false))]);
        }
    }

    /// A kid has the voice of the parent that it took after, or one of its own, and both
    /// horns whatever that parent lost.
    pub(super) fn new_kid(&mut self, random: &mut TickRandom) {
        if !self.is_goat() {
            return;
        }
        self.metadata
            .retain(|(i, _)| *i != LEFT_HORN && *i != RIGHT_HORN);
        if random.next_below(1000) < SCREAMS {
            self.describe(vec![(SCREAMING, MetadataValue::Bool(true))]);
        }
    }

    /// The sound of a goat that does `what`, `milk` or `eat`, and who hears it as what.
    pub(super) fn goat_sound(&self, what: &str) -> (String, SoundCategory) {
        let voice = if self.screams() { "screaming." } else { "" };
        let name = format!("entity.goat.{voice}{what}");
        (name, SoundCategory::Neutral)
    }
}

impl State {
    /// `summon goat` with `IsScreamingGoat`. Returns whether there is a goat now.
    pub(crate) fn summon_goat(&mut self, world: &str, at: [f64; 3], screams: bool) -> bool {
        let goat = self.add_lasting(world, "goat", at, 0.0);
        let Some(e) = goat.and_then(|id| self.entities.all.get_mut(&id)) else {
            return false;
        };
        // Vanilla gives one summoned with data both horns.
        e.describe(vec![
            (SCREAMING, MetadataValue::Bool(screams)),
            (LEFT_HORN, MetadataValue::Bool(true)),
            (RIGHT_HORN, MetadataValue::Bool(true)),
        ]);
        true
    }

    /// A goat that takes its food is heard eating it.
    pub(super) fn goat_eats(&mut self, id: EntityId) {
        let Some(e) = self.entities.all.get(&id).filter(|e| e.is_goat()) else {
            return;
        };
        let (name, category) = e.goat_sound("eat");
        let (world, at) = (e.world.clone(), e.position);
        let mut random = TickRandom::new(&[self.tick, SALT, id.0]);
        let tenths = u16::try_from(8 + random.next_below(5)).unwrap_or(10);
        let pitch = f32::from(tenths) / 10.0;
        self.sound_near(&world, at, &name, category, (1.0, pitch));
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used, reason = "tests fail loudly")]

    use super::*;
    use crate::kernel::entity_tracking::EntityKind;

    #[test]
    fn a_kid_has_both_horns_and_the_voice_of_its_parent() {
        let goat = EntityKind::by_name("goat").expect("goats are a type");
        let mut kid = Entity::new("w".into(), uuid::Uuid::nil(), goat, [0.0; 3]);
        kid.metadata = vec![
            (SCREAMING, MetadataValue::Bool(true)),
            (LEFT_HORN, MetadataValue::Bool(false)),
        ];
        kid.new_kid(&mut TickRandom::new(&[1]));
        assert!(kid.screams());
        assert!(kid.metadata.iter().all(|(i, _)| *i != LEFT_HORN));
    }
}
