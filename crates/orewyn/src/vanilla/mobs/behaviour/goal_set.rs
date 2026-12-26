//! The goals that an animal has, each with its priority.

use orewyn_shared::ai::goals::{Goal, GoalSelector};

use super::anger::Attack;
use super::breed::Breed;
use super::flee::Flee;
use super::follow_owner::FollowOwner;
use super::follow_parent::FollowParent;
use super::graze::Graze;
use super::home::Home;
use super::hover::Hover;
use super::look;
use super::panic::Panic;
use super::pollinate::Pollinate;
use super::sit::Sit;
use super::swell::Swell;
use super::{Animal, Body, Hostile, stroll::Stroll, tempt::Tempt};

/// The blocks within which a player draws the eyes of a mob that hunts.
const HUNTER_LOOK: f64 = 8.0;

/// The goals of one animal.
pub(super) type Goals = GoalSelector<Body, dyn Goal<Body> + Send>;

/// The goals of a new `animal`.
pub(super) fn of(animal: &Animal) -> Goals {
    if let Some(hostile) = animal.hostile {
        return hunter(animal, hostile);
    }
    let mut goals = Goals::default();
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
        // A rabbit does not look around at random.
        if animal.hare.is_none() {
            goals.add_boxed(10, Box::new(look::Around::default()));
        }
    }
    goals
}

/// The goals of a mob that goes for players, as those of `Creeper`.
fn hunter(animal: &Animal, hostile: Hostile) -> Goals {
    let mut goals = Goals::default();
    goals.add_boxed(2, Box::new(Swell));
    goals.add_boxed(3, Box::new(Flee::feared(hostile.flee)));
    goals.add_boxed(4, Box::new(Attack));
    goals.add_boxed(5, Box::new(Stroll::new(animal.stroll)));
    goals.add_boxed(6, Box::new(look::AtPlayer::new(HUNTER_LOOK)));
    goals.add_boxed(6, Box::new(look::Around::default()));
    goals
}

/// The goals of a new monster.
pub(super) fn of_monster() -> Goals {
    let mut goals = Goals::default();
    goals.add_boxed(2, Box::new(Attack));
    goals.add_boxed(7, Box::new(Stroll::new(1.0)));
    goals.add_boxed(8, Box::new(look::AtPlayer::new(look::RANGE)));
    goals.add_boxed(8, Box::new(look::Around::default()));
    goals
}
