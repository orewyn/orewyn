//! One animal from tick to tick: its goals, the path that it walks and where its head points.

use orewyn_shared::ai::block_of;
use orewyn_shared::ai::goals::{Goal, GoalSelector, is_full_tick};
use orewyn_shared::world::mobs::{Curl, MobAction, MobMind, MobSenses, MobWorld};
use orewyn_shared::world::physics::Drive;
use orewyn_shared::world::ticks::TickRandom;

use super::breed::Breed;
use super::curl::Curling;
use super::follow_owner::FollowOwner;
use super::follow_parent::FollowParent;
use super::graze::Graze;
use super::head::Head;
use super::home::Home;
use super::hover::Hover;
use super::lay::Lay;
use super::leash;
use super::look;
use super::panic::Panic;
use super::pollinate::Pollinate;
use super::sit::Sit;
use super::way::Path;
use super::{Animal, Body, HiveLife, stroll::Stroll, tempt::Tempt};

/// How far any goal sees players and peers.
const SEEN: f64 = 16.0;

/// The mind of one animal.
pub struct Mind {
    grazes: bool,
    pub(super) speed: f32,
    pub(super) flight: Option<f32>,
    goals: GoalSelector<Body, dyn Goal<Body> + Send>,
    pub(super) body: Body,
    pub(super) path: Option<Path>,
    /// The wait for the next egg of one that lays.
    lay: Option<Lay>,
    /// The shell of one that rolls up.
    curling: Option<Curling>,
    head: Head,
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
        let mut goals: GoalSelector<Body, dyn Goal<Body> + Send> = GoalSelector::default();
        goals.add_boxed(3, Box::new(Breed::default()));
        goals.add_boxed(4, Box::new(Tempt::new(animal.food, animal.tempt)));
        goals.add_boxed(6, Box::new(FollowParent::new(animal.follow_parent)));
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
            goals.add_boxed(9, Box::new(look::AtPlayer::default()));
            goals.add_boxed(10, Box::new(look::Around::default()));
        }
        let mut random = TickRandom::new(&[seed]);
        let lay = animal.lays.then(|| Lay::new(&mut random));
        Self {
            grazes: animal.grazes,
            speed: animal.speed,
            flight: animal.flight,
            goals,
            body: Body {
                feet: [0.0; 3],
                eye_y: 0.0,
                players: Vec::new(),
                random,
                walking: false,
                wanted: None,
                look: None,
                baby: false,
                in_love: false,
                hurt: false,
                peers: Vec::new(),
                mate: None,
                sitting: false,
                owner: None,
                hive: HiveLife::default(),
                grazeable: false,
                graze: None,
            },
            path: None,
            lay,
            curling: animal.curls.then(Curling::default),
            head: Head::default(),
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
        let feet = senses.feet;
        self.body.players.clear();
        let near = |at: [f64; 3]| {
            let far: f64 = (0..3).map(|i| (at[i] - feet[i]).powi(2)).sum();
            far <= SEEN * SEEN
        };
        let seen = senses.players.iter().filter(|p| near(p.feet));
        self.body.players.extend(seen.cloned());
        (self.body.baby, self.body.in_love) = (senses.baby, senses.in_love);
        // One that rolls up runs from its surroundings only, not from who hits it.
        self.body.hurt = senses.hurt && !(self.curling.is_some() && senses.attacked);
        (self.body.sitting, self.body.owner) = (senses.sitting, senses.owner);
        self.body.mate = None;
        self.body.peers.clear();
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
            teleport: None,
            enter: None,
            gathered: false,
            graze: None,
            curl,
        }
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
        MobAction {
            yaw,
            head,
            drive,
            flight,
            mate,
            lays,
            teleport,
            enter: self.body.hive.enter.take(),
            gathered: std::mem::take(&mut self.body.hive.gathered),
            graze: self.body.graze.take(),
            curl,
        }
    }
}
