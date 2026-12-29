//! A new animal or monster: its numbers and the goals that it starts with.

use orewyn_shared::world::ticks::TickRandom;

use super::Mind;
use crate::vanilla::mobs::behaviour::anger::Jaws;
use crate::vanilla::mobs::behaviour::breach::Breach;
use crate::vanilla::mobs::behaviour::curl::Curling;
use crate::vanilla::mobs::behaviour::goal_set::{self, Goals};
use crate::vanilla::mobs::behaviour::head::Head;
use crate::vanilla::mobs::behaviour::hop::Hop;
use crate::vanilla::mobs::behaviour::lay::Lay;
use crate::vanilla::mobs::behaviour::swell::Charge;
use crate::vanilla::mobs::behaviour::way::FOLLOW_RANGE;
use crate::vanilla::mobs::behaviour::{Animal, Body, Hunter};

impl Mind {
    /// The mind of a new `animal`.
    #[must_use]
    pub fn new(animal: Animal, seed: u64) -> Self {
        let mut random = TickRandom::new(&[seed]);
        let lay = animal.lays.then(|| Lay::new(&mut random));
        let spawned = Self::with(goal_set::of(&animal), random, animal.speed, seed);
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a follow range is a few blocks"
        )]
        let follow_range = animal
            .hostile
            .map_or(spawned.follow_range, |h| h.monster.follow_range as f32);
        Self {
            follow_range,
            charge: animal.hostile.map(|_| Charge::default()),
            grazes: animal.grazes,
            flight: animal.flight,
            lay,
            curling: animal.curls.then(Curling::default),
            hop: animal.hare.map(|_| Hop::default()),
            ..spawned
        }
    }

    /// The mind of a new monster.
    #[must_use]
    pub fn hunter(hunter: Hunter, seed: u64) -> Self {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a follow range is a few blocks"
        )]
        let follow_range = hunter.monster.follow_range as f32;
        Self {
            follow_range,
            baby_speed: hunter.baby_speed,
            ..Self::with(
                goal_set::of_monster(),
                TickRandom::new(&[seed]),
                hunter.speed,
                seed,
            )
        }
    }

    fn with(goals: Goals, random: TickRandom, speed: f32, spread_by: u64) -> Self {
        Self {
            grazes: false,
            speed,
            flight: None,
            goals,
            body: Body::new(random),
            path: None,
            straight: None,
            lay: None,
            curling: None,
            hop: None,
            charge: None,
            head: Head::default(),
            jaws: Jaws::default(),
            breach: Breach::default(),
            follow_range: FOLLOW_RANGE,
            baby_speed: 1.0,
            age: 0,
            spread: u32::from(spread_by.is_multiple_of(2)),
        }
    }
}
