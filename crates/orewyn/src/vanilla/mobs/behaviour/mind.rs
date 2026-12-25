//! One animal from tick to tick: its goals, the path that it walks and where its head points.

use orewyn_shared::ai::block_of;
use orewyn_shared::ai::goals::{Goal, GoalSelector, is_full_tick};
use orewyn_shared::world::mobs::{MobAction, MobMind, MobSenses, MobWorld};
use orewyn_shared::world::physics::Drive;
use orewyn_shared::world::ticks::TickRandom;

use super::breed::Breed;
use super::follow_owner::FollowOwner;
use super::follow_parent::FollowParent;
use super::home::Home;
use super::hover::Hover;
use super::leash;
use super::look::{self, wrap};
use super::panic::Panic;
use super::pollinate::Pollinate;
use super::sit::Sit;
use super::way::Path;
use super::{Animal, Body, HiveLife, stroll::Stroll, tempt::Tempt};

/// How far any goal sees players and peers.
const SEEN: f64 = 16.0;
/// The most that the head turns in a tick, and that it turns from the body, in degrees.
const HEAD_SPEED: f32 = 10.0;
const HEAD_TURN: f32 = 75.0;
const HEAD_PITCH: f32 = 40.0;

/// The mind of one animal.
pub struct Mind {
    pub(super) speed: f32,
    pub(super) flight: Option<f32>,
    goals: GoalSelector<Body, dyn Goal<Body> + Send>,
    pub(super) body: Body,
    pub(super) path: Option<Path>,
    head: Option<[f32; 2]>,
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
            goals.add_boxed(7, Box::new(Stroll::new(animal.stroll)));
            goals.add_boxed(8, Box::new(look::AtPlayer::default()));
            goals.add_boxed(9, Box::new(look::Around::default()));
        }
        Self {
            speed: animal.speed,
            flight: animal.flight,
            goals,
            body: Body {
                feet: [0.0; 3],
                eye_y: 0.0,
                players: Vec::new(),
                random: TickRandom::new(&[seed]),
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
            },
            path: None,
            head: None,
            age: 0,
            spread: u32::from(seed.is_multiple_of(2)),
        }
    }

    fn choose(&mut self, senses: &MobSenses<'_>) {
        self.body.feet = senses.feet;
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
        self.body.hurt = senses.hurt;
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

    /// Turns the head a step towards what it looks at, or back to the body.
    fn turn_head(&mut self, senses: &MobSenses<'_>, yaw: f32) -> [f32; 2] {
        let [was, _] = self.head.unwrap_or([yaw, 0.0]);
        let (to_yaw, pitch) = self.body.look.map_or((yaw, 0.0), |at| {
            let [x, z] = [at[0] - senses.feet[0], at[2] - senses.feet[2]];
            let up = at[1] - self.body.eye_y;
            #[allow(clippy::cast_possible_truncation, reason = "angles in degrees fit")]
            let angles = (
                z.atan2(x).to_degrees() as f32 - 90.0,
                -up.atan2(x.hypot(z)).to_degrees() as f32,
            );
            angles
        });
        let turn = wrap(to_yaw - was).clamp(-HEAD_SPEED, HEAD_SPEED);
        let head = [wrap(was + turn), pitch.clamp(-HEAD_PITCH, HEAD_PITCH)];
        self.head = Some(head);
        head
    }
}

impl MobMind for Mind {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        self.choose(&senses);
        if let Some(holder) = senses.leash {
            self.body.wanted = Some(leash::wanted(senses.feet, holder));
        }
        let teleport = self.jump(world);
        self.plan(&senses, world);
        let step = self.walk(&senses);
        let walks = step.is_some();
        let (mut yaw, mut drive) = step.unwrap_or_else(|| (senses.yaw, Drive::default()));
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
        let mut head = self.turn_head(&senses, yaw);
        // A head that turns further than the neck goes: the body of a mob that stands
        // follows it, and one that walks holds it back, so as to keep its way.
        let neck = wrap(head[0] - yaw);
        if neck.abs() > HEAD_TURN {
            if walks {
                head[0] = wrap(yaw + HEAD_TURN.copysign(neck));
                self.head = Some(head);
            } else {
                yaw = wrap(head[0] - HEAD_TURN.copysign(neck));
            }
        }
        let mate = self.body.mate.take();
        MobAction {
            yaw,
            head,
            drive,
            flight,
            mate,
            teleport,
            enter: self.body.hive.enter.take(),
            gathered: std::mem::take(&mut self.body.hive.gathered),
        }
    }
}
