//! One animal from tick to tick: its goals, the path that it walks and where its head points.

use orewyn_shared::ai::goals::{Goal, GoalSelector, is_full_tick};
use orewyn_shared::ai::{Walk, block_of};
use orewyn_shared::world::mobs::{MobAction, MobMind, MobSenses, MobWorld};
use orewyn_shared::world::paths::{PathMode, PathQuery};
use orewyn_shared::world::physics::Drive;
use orewyn_shared::world::ticks::TickRandom;

use super::breed::Breed;
use super::follow_owner::FollowOwner;
use super::follow_parent::FollowParent;
use super::ground;
use super::leash;
use super::look::{self, wrap};
use super::panic::Panic;
use super::sit::Sit;
use super::{Animal, Body, Wanted, stroll::Stroll, tempt::Tempt};

/// How far any goal sees players and peers.
const SEEN: f64 = 16.0;
/// How long a path may be: the `follow_range` attribute.
const FOLLOW_RANGE: f32 = 16.0;
/// A path that is not walked in this many ticks is given up.
const STUCK: u32 = 200;
/// The ticks between two paths to someone who moves.
const REPATH: u32 = 10;
/// The most that the head turns in a tick, and that it turns from the body, in degrees.
const HEAD_SPEED: f32 = 10.0;
const HEAD_TURN: f32 = 75.0;
const HEAD_PITCH: f32 = 40.0;

struct Path {
    walk: Walk,
    speed: f32,
    target: [i32; 3],
    /// Whether it leads to someone, and not to a place of a stroll.
    follows: bool,
    age: u32,
}

/// The mind of one animal.
pub struct Mind {
    speed: f32,
    goals: GoalSelector<Body, dyn Goal<Body> + Send>,
    body: Body,
    path: Option<Path>,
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
        goals.add_boxed(1, Box::new(Panic::new(animal.panic)));
        goals.add_boxed(2, Box::new(Sit));
        goals.add_boxed(3, Box::new(Breed::default()));
        goals.add_boxed(4, Box::new(Tempt::new(animal.food, animal.tempt)));
        goals.add_boxed(5, Box::new(FollowOwner::default()));
        goals.add_boxed(6, Box::new(FollowParent::new(animal.follow_parent)));
        goals.add_boxed(7, Box::new(Stroll::new(animal.stroll)));
        goals.add_boxed(8, Box::new(look::AtPlayer::default()));
        goals.add_boxed(9, Box::new(look::Around::default()));
        Self {
            speed: animal.speed,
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
        self.age = self.age.saturating_add(1);
        if is_full_tick(self.age, self.spread) {
            self.goals.tick(&mut self.body);
        } else {
            self.goals.tick_running(&mut self.body, false);
        }
    }

    /// Finds the path that a goal asked for.
    fn plan(&mut self, senses: &MobSenses<'_>, world: &mut dyn MobWorld) {
        let in_water = world.water(block_of(senses.feet));
        // A mob in the air waits for the ground.
        if !senses.on_ground && !in_water {
            return;
        }
        let (targets, speed, follows) = match self.body.wanted.take() {
            None => return,
            // A jump is taken before this.
            Some(Wanted::Stay | Wanted::Teleport(_)) => return self.path = None,
            Some(Wanted::Stroll(targets, speed)) => {
                let stands = targets.into_iter().find_map(|t| ground::standing(world, t));
                (stands, speed, false)
            }
            Some(Wanted::Follow(feet, speed)) => {
                let target = block_of(feet);
                let current = self.path.as_ref();
                if current.is_some_and(|p| p.follows && (p.target == target || p.age < REPATH)) {
                    return;
                }
                (Some(target), speed, true)
            }
        };
        let [width, height, _] = senses.size;
        self.path = targets.and_then(|target| {
            let mut query = PathQuery::new(0, PathMode::Walk, senses.feet, width, height, target);
            (query.follow_range, query.can_float) = (FOLLOW_RANGE, true);
            (query.on_ground, query.in_water) = (senses.on_ground, in_water);
            let found = world.find_path(&query)?;
            Some(Path {
                walk: Walk::new(&found),
                speed,
                target,
                follows,
                age: 0,
            })
        });
    }

    /// Where a goal asked to jump to, if there is a place to stand.
    fn jump(&mut self, world: &dyn MobWorld) -> Option<[f64; 3]> {
        let Some(Wanted::Teleport(places)) = &self.body.wanted else {
            return None;
        };
        let to = ground::landing(world, places)?;
        (self.body.wanted, self.path) = (None, None);
        Some(to)
    }

    fn walk(&mut self, senses: &MobSenses<'_>) -> Option<(f32, Drive)> {
        let path = self.path.as_mut()?;
        path.age += 1;
        let speed = self.speed * path.speed;
        let step = (path.age < STUCK)
            .then(|| path.walk.steer(senses.feet, senses.size[0], speed))
            .flatten();
        if step.is_none() {
            self.path = None;
        }
        step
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
            mate,
            teleport,
        }
    }
}
