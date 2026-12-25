//! The goals that a new animal or monster starts with.

use orewyn_shared::ai::goals::{Goal, GoalSelector};
use orewyn_shared::world::ticks::TickRandom;

use super::Mind;
use crate::vanilla::mobs::behaviour::anger::{Attack, Jaws};
use crate::vanilla::mobs::behaviour::breach::Breach;
use crate::vanilla::mobs::behaviour::breed::Breed;
use crate::vanilla::mobs::behaviour::curl::Curling;
use crate::vanilla::mobs::behaviour::flee::Flee;
use crate::vanilla::mobs::behaviour::follow_owner::FollowOwner;
use crate::vanilla::mobs::behaviour::follow_parent::FollowParent;
use crate::vanilla::mobs::behaviour::graze::Graze;
use crate::vanilla::mobs::behaviour::head::Head;
use crate::vanilla::mobs::behaviour::home::Home;
use crate::vanilla::mobs::behaviour::hop::Hop;
use crate::vanilla::mobs::behaviour::hover::Hover;
use crate::vanilla::mobs::behaviour::lay::Lay;
use crate::vanilla::mobs::behaviour::look;
use crate::vanilla::mobs::behaviour::panic::Panic;
use crate::vanilla::mobs::behaviour::pollinate::Pollinate;
use crate::vanilla::mobs::behaviour::sit::Sit;
use crate::vanilla::mobs::behaviour::way::FOLLOW_RANGE;
use crate::vanilla::mobs::behaviour::{Animal, Body, Hunter, stroll::Stroll, tempt::Tempt};

impl Mind {
    /// The mind of a new `animal`.
    #[must_use]
    pub fn new(animal: Animal, seed: u64) -> Self {
        let mut goals: GoalSelector<Body, dyn Goal<Body> + Send> = GoalSelector::default();
        if animal.fights.is_some() {
            goals.add_boxed(3, Box::new(Attack));
        }
        let breed = animal.hare.map_or(1.0, |h| h.breed);
        goals.add_boxed(3, Box::new(Breed::new(breed)));
        goals.add_boxed(4, Box::new(Tempt::new(animal.food, animal.tempt)));
        if let Some(hare) = animal.hare {
            goals.add_boxed(5, Box::new(Flee::new(hare.flee)));
        } else {
            goals.add_boxed(6, Box::new(FollowParent::new(animal.follow_parent)));
        }
        if animal.hive {
            goals.add_boxed(5, Box::new(Pollinate::default()));
            goals.add_boxed(5, Box::new(Home));
        }
        if animal.flight.is_some() {
            goals.add_boxed(8, Box::new(Hover));
        } else {
            goals.add_boxed(1, Box::new(Panic::new(animal.panic)));
            goals.add_boxed(2, Box::new(Sit));
            goals.add_boxed(5, Box::new(FollowOwner::default()));
            if animal.grazes {
                goals.add_boxed(7, Box::new(Graze::default()));
            }
            goals.add_boxed(8, Box::new(Stroll::new(animal.stroll)));
            let range = animal.hare.map_or(look::RANGE, |h| h.look);
            goals.add_boxed(9, Box::new(look::AtPlayer::new(range)));
            // `Rabbit` has no `RandomLookAroundGoal`.
            if animal.hare.is_none() {
                goals.add_boxed(10, Box::new(look::Around::default()));
            }
        }
        let mut random = TickRandom::new(&[seed]);
        let lay = animal.lays.then(|| Lay::new(&mut random));
        Self {
            grazes: animal.grazes,
            flight: animal.flight,
            lay,
            curling: animal.curls.then(Curling::default),
            hop: animal.hare.map(|_| Hop::default()),
            ..Self::with(goals, random, animal.speed, seed)
        }
    }

    /// The mind of a new monster.
    #[must_use]
    pub fn hunter(hunter: Hunter, seed: u64) -> Self {
        let mut goals: GoalSelector<Body, dyn Goal<Body> + Send> = GoalSelector::default();
        goals.add_boxed(2, Box::new(Attack));
        goals.add_boxed(7, Box::new(Stroll::new(1.0)));
        goals.add_boxed(8, Box::new(look::AtPlayer::new(look::RANGE)));
        goals.add_boxed(8, Box::new(look::Around::default()));
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a follow range is a few blocks"
        )]
        let follow_range = hunter.monster.follow_range as f32;
        Self {
            follow_range,
            baby_speed: hunter.baby_speed,
            ..Self::with(goals, TickRandom::new(&[seed]), hunter.speed, seed)
        }
    }

    fn with(
        goals: GoalSelector<Body, dyn Goal<Body> + Send>,
        random: TickRandom,
        speed: f32,
        spread_by: u64,
    ) -> Self {
        Self {
            grazes: false,
            speed,
            flight: None,
            goals,
            body: Body::new(random),
            path: None,
            lay: None,
            curling: None,
            hop: None,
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
