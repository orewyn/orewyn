//! One animal from tick to tick: its goals, the path that it walks and where its head points.

use orewyn_shared::ai::block_of;
use orewyn_shared::ai::goals::{Goal, GoalSelector, is_full_tick};
use orewyn_shared::world::mobs::{Curl, Fuse, MobAction, MobMind, MobSenses, MobWorld};
use orewyn_shared::world::physics::Drive;
use orewyn_shared::world::ticks::TickRandom;

use super::anger::{Attack, Jaws};
use super::breed::Breed;
use super::curl::Curling;
use super::flee::Flee;
use super::follow_owner::FollowOwner;
use super::follow_parent::FollowParent;
use super::graze::Graze;
use super::head::Head;
use super::home::Home;
use super::hop::Hop;
use super::hover::Hover;
use super::lay::Lay;
use super::leash;
use super::look;
use super::panic::Panic;
use super::pollinate::Pollinate;
use super::sit::Sit;
use super::swell::{Charge, Swell};
use super::way::Path;
use super::{Animal, Body, Hostile, SEEN, stroll::Stroll, tempt::Tempt};

/// The blocks within which a player draws the eyes of a mob that hunts.
const HUNTER_LOOK: f64 = 8.0;

type Goals = GoalSelector<Body, dyn Goal<Body> + Send>;

/// The goals of an animal.
fn goals(animal: &Animal) -> Goals {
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
        // `Rabbit` has no `RandomLookAroundGoal`.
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

/// The mind of one animal.
pub struct Mind {
    grazes: bool,
    pub(super) speed: f32,
    pub(super) flight: Option<f32>,
    goals: Goals,
    pub(super) body: Body,
    pub(super) path: Option<Path>,
    /// The wait for the next egg of one that lays.
    lay: Option<Lay>,
    /// The shell of one that rolls up.
    curling: Option<Curling>,
    /// The hops of one that hops.
    hop: Option<Hop>,
    /// The fuse of one that explodes.
    charge: Option<Charge>,
    head: Head,
    jaws: Jaws,
    age: u32,
    /// Spreads the mobs over the two kinds of ticks.
    spread: u32,
}

impl std::fmt::Debug for Mind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Mind")
            .field("body", &self.body)
            .finish_non_exhaustive()
    }
}

impl Mind {
    /// The mind of a new `animal`.
    #[must_use]
    pub fn new(animal: Animal, seed: u64) -> Self {
        let goals = animal
            .hostile
            .map_or_else(|| goals(&animal), |h| hunter(&animal, h));
        let mut random = TickRandom::new(&[seed]);
        let lay = animal.lays.then(|| Lay::new(&mut random));
        Self {
            grazes: animal.grazes,
            speed: animal.speed,
            flight: animal.flight,
            goals,
            body: Body::new(random),
            path: None,
            lay,
            curling: animal.curls.then(Curling::default),
            hop: animal.hare.map(|_| Hop::default()),
            charge: animal.hostile.map(|_| Charge::default()),
            head: Head::default(),
            jaws: Jaws::default(),
            age: 0,
            spread: u32::from(seed.is_multiple_of(2)),
        }
    }

    fn choose(&mut self, senses: &MobSenses<'_>, world: &dyn MobWorld) {
        self.body.feet = senses.feet;
        self.body.grazeable = self.grazes && world.grazeable(block_of(senses.feet));
        self.body.graze = None;
        self.body.eye_y = senses.feet[1] + f64::from(senses.size[2]);
        self.body.walking = self.path.is_some();
        self.body.see(senses.feet, senses.players);
        (self.body.baby, self.body.in_love) = (senses.baby, senses.in_love);
        // One that rolls up runs from its surroundings only, not from who hits it.
        self.body.hurt = senses.hurt && !(self.curling.is_some() && senses.attacked);
        (self.body.sitting, self.body.owner) = (senses.sitting, senses.owner);
        (self.body.target, self.body.sees_target) = (senses.target, senses.sees_target);
        self.body.ignited = senses.ignited;
        self.body.feared.clear();
        self.body.feared.extend_from_slice(senses.feared);
        self.body.mate = None;
        self.body.peers.clear();
        let feet = senses.feet;
        let near = |at: [f64; 3]| {
            let far: f64 = (0..3).map(|i| (at[i] - feet[i]).powi(2)).sum();
            far <= SEEN * SEEN
        };
        if senses.baby || senses.in_love {
            let others = senses.peers.iter().filter(|p| p.id != senses.id);
            self.body.peers.extend(others.filter(|p| near(p.feet)));
        }
        self.remember(senses);
        self.age = self.age.saturating_add(1);
        if is_full_tick(self.age, self.spread) {
            self.goals.tick(&mut self.body);
        } else {
            self.goals.tick_running(&mut self.body, false);
        }
    }

    /// Takes in what a mob that lives in a hive senses.
    fn remember(&mut self, senses: &MobSenses<'_>) {
        let Some(forage) = senses.forage else {
            return;
        };
        let hive = &mut self.body.hive;
        (hive.nectar, hive.homeward) = (forage.nectar, forage.homeward);
        hive.without_nectar = if forage.nectar {
            0
        } else {
            hive.without_nectar.saturating_add(1)
        };
        (hive.enter, hive.gathered) = (None, false);
        if let Some(found) = forage.found {
            (hive.flower, hive.home) = (found.flower, found.hive);
        }
    }
}

impl Mind {
    /// Moves the shell of one that rolls up.
    fn curl(&mut self, senses: &MobSenses<'_>, world: &dyn MobWorld) -> Option<Curl> {
        let panics = senses.hurt && !senses.attacked;
        let calm = !panics && senses.leash.is_none() && !world.water(block_of(senses.feet));
        self.curling
            .as_mut()?
            .tick(senses, calm, &mut self.body.random)
    }

    /// What a mob does that is curled up: nothing, but what grows in it still does.
    fn lie(&mut self, senses: &MobSenses<'_>, curl: Option<Curl>) -> MobAction {
        (self.path, self.body.wanted) = (None, None);
        MobAction {
            yaw: senses.yaw,
            head: [senses.yaw, 0.0],
            drive: Drive {
                floats: true,
                ..Drive::default()
            },
            flight: None,
            mate: None,
            lays: self.shed(senses),
            hop: None,
            teleport: None,
            enter: None,
            gathered: false,
            graze: None,
            bites: false,
            curl,
            fuse: None,
        }
    }

    /// Moves the fuse of one that explodes.
    fn swell(&mut self, senses: &MobSenses<'_>) -> Option<Fuse> {
        let rises = senses.ignited || self.body.swelling;
        self.charge.as_mut()?.tick(rises)
    }

    /// Whether a grown one lays an egg or sheds now.
    fn shed(&mut self, senses: &MobSenses<'_>) -> bool {
        let grown = self.lay.as_mut().filter(|_| !senses.baby);
        grown.is_some_and(|lay| lay.tick(&mut self.body.random))
    }
}

impl MobMind for Mind {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let curl = self.curl(&senses, world);
        if self.curling.as_ref().is_some_and(Curling::curled) {
            return self.lie(&senses, curl);
        }
        self.choose(&senses, world);
        if let Some(holder) = senses.leash {
            self.body.wanted = Some(leash::wanted(senses.feet, holder));
        }
        let teleport = self.jump(world);
        self.plan(&senses, world);
        let step = self.walk(&senses);
        let walks = step.is_some();
        let (yaw, mut drive) = step.unwrap_or_else(|| (senses.yaw, Drive::default()));
        drive.floats = true;
        let hop = self.hop.as_mut().and_then(|hop| {
            let pace = self.path.as_ref().map_or(0.0, |p| p.speed);
            hop.step(senses.on_ground, walks, pace, &mut drive)
        });
        // A flier goes up by its vertical input and never jumps.
        let flight = self.flight.map(|_| {
            drive.jump = false;
            let climb = self
                .path
                .as_ref()
                .map_or(0.0, |p| p.walk.climb(senses.feet));
            climb * drive.speed
        });
        drive.jump |= world.water(block_of(senses.feet));
        let (look, eye_y) = (self.body.look, self.body.eye_y);
        let (yaw, head) = self.head.turn(&senses, look, eye_y, yaw, walks);
        let mate = self.body.mate.take();
        let lays = self.shed(&senses);
        let bites = self.jaws.tick(&self.body, senses.size);
        let fuse = self.swell(&senses);
        MobAction {
            bites,
            yaw,
            head,
            drive,
            flight,
            mate,
            lays,
            hop,
            teleport,
            enter: self.body.hive.enter.take(),
            gathered: std::mem::take(&mut self.body.hive.gathered),
            graze: self.body.graze.take(),
            curl,
            fuse,
        }
    }
}
