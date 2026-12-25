//! A fish, as `AbstractFish` of 26.4.1: it swims about, keeps away from players and darts
//! off when it is hurt. Out of water it does nothing of its own.
//!
//! `ponytail:` no schools, no puffing up of a pufferfish, and it turns at once where
//! vanilla turns by at most 90 degrees a tick. Upgrade path: `FollowFlockLeaderGoal` and
//! `PufferfishPuffGoal`, each with what it needs of others near it.

use orewyn_shared::ai::block_of;
use orewyn_shared::ai::goals::{Flag, Flags, Goal, GoalSelector, is_full_tick};
use orewyn_shared::world::mobs::{MobAction, MobMind, MobSenses, MobWorld};
use orewyn_shared::world::paths::{PathMode, PathQuery};
use orewyn_shared::world::physics::Drive;
use orewyn_shared::world::ticks::TickRandom;

use super::head::Head;
use super::panic::Panic;
use super::stroll::Stroll;
use super::way::{FOLLOW_RANGE, Path, STUCK};
use super::{Body, Wanted};

/// The `movement_speed` attribute of a mob that states none.
const SPEED: f32 = 0.7;
/// `RandomSwimmingGoal`: one chance in this many ticks.
const SWIM: u32 = 40;
const PANIC: f32 = 1.25;
/// `AvoidEntityGoal`: the range, and the speed far from the player and near.
const AVOIDS: f64 = 8.0;
const AWAY: [f32; 2] = [1.6, 1.4];
const NEAR: f64 = 7.0;
/// The blocks to each side, and up and down, of where it flees to.
const FLEE: [i32; 2] = [16, 7];
const TRIES: usize = 10;

/// Keeps away from the nearest player.
#[derive(Default)]
struct Avoid {
    /// Where it may flee to and how fast. Kept until it starts, since what it interrupts
    /// asks the mob to stop first.
    flight: (Vec<[i32; 3]>, f32),
}

impl Goal<Body> for Avoid {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, body: &mut Body) -> bool {
        let Some(from) = body.nearest(AVOIDS, |_| true).map(|p| p.feet) else {
            return false;
        };
        let [x, y, z] = block_of(body.feet);
        let [side, height] = FLEE;
        let speed = AWAY[usize::from(body.distance_sq(from) < NEAR * NEAR)];
        let targets: Vec<[i32; 3]> = (0..TRIES)
            .map(|_| {
                let mut near = |r: i32| body.random.next_between(-r, r);
                [x + near(side), y + near(height), z + near(side)]
            })
            // Only farther from the player than it is now.
            .filter(|&[x, _, z]| {
                let far = |at: [f64; 3]| (at[0] - from[0]).hypot(at[2] - from[2]);
                far([f64::from(x) + 0.5, 0.0, f64::from(z) + 0.5]) > far(body.feet)
            })
            .collect();
        self.flight = (targets, speed);
        true
    }

    fn can_continue(&mut self, body: &mut Body) -> bool {
        body.walking
    }

    fn start(&mut self, body: &mut Body) {
        let (targets, speed) = std::mem::take(&mut self.flight);
        body.wanted = Some(Wanted::Stroll(targets, speed));
        body.walking = true;
    }

    fn stop(&mut self, body: &mut Body) {
        body.wanted = Some(Wanted::Stay);
    }
}

/// The mind of one fish.
pub struct FishMind {
    goals: GoalSelector<Body, dyn Goal<Body> + Send>,
    body: Body,
    path: Option<Path>,
    /// What it swims at now, which follows what it wants by an eighth each tick.
    speed: f32,
    head: Head,
    age: u32,
    spread: u32,
}

impl std::fmt::Debug for FishMind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FishMind")
            .field("body", &self.body)
            .finish_non_exhaustive()
    }
}

impl FishMind {
    /// The mind of a new fish.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut goals: GoalSelector<Body, dyn Goal<Body> + Send> = GoalSelector::default();
        goals.add_boxed(0, Box::new(Panic::new(PANIC)));
        goals.add_boxed(2, Box::new(Avoid::default()));
        goals.add_boxed(4, Box::new(Stroll::every(1.0, SWIM)));
        Self {
            goals,
            body: Body::new(TickRandom::new(&[seed])),
            path: None,
            speed: 0.0,
            head: Head::default(),
            age: 0,
            spread: u32::from(seed.is_multiple_of(2)),
        }
    }

    /// Finds the way through the water to the first target that is water.
    fn plan(&mut self, senses: &MobSenses<'_>, world: &mut dyn MobWorld) {
        let (targets, speed) = match self.body.wanted.take() {
            Some(Wanted::Stroll(targets, speed)) => (targets, speed),
            Some(_) => return self.path = None,
            None => return,
        };
        let [width, height, _] = senses.size;
        let target = targets.into_iter().find(|&t| world.water(t));
        self.path = target.and_then(|target| {
            let mode = PathMode::Swim;
            let mut query = PathQuery::new(0, mode, senses.feet, width, height, target);
            query.follow_range = FOLLOW_RANGE;
            (query.on_ground, query.in_water) = (senses.on_ground, true);
            let found = world.find_path(&query)?;
            Some(Path::new(&found, speed, target))
        });
    }

    /// `FishMoveControl`: the yaw, the drive and what it adds to its speed upwards.
    fn steer(&mut self, senses: &MobSenses<'_>) -> Option<(f32, Drive, f32)> {
        let path = self.path.as_mut()?;
        path.age += 1;
        let wanted = SPEED * path.speed;
        let speed = self.speed + (wanted - self.speed) * 0.125;
        let width = senses.size[0];
        let step = (path.age < STUCK)
            .then(|| path.walk.steer(senses.feet, width, speed))
            .flatten();
        let (Some((yaw, mut drive)), Some(to)) = (step, path.walk.ahead(width)) else {
            self.path = None;
            return None;
        };
        self.speed = speed;
        drive.jump = false;
        let way: [f64; 3] = std::array::from_fn(|i| to[i] - senses.feet[i]);
        let far = way.iter().map(|v| v * v).sum::<f64>().sqrt();
        #[expect(clippy::cast_possible_truncation, reason = "a part of 1")]
        let up = (way[1] / far.max(1.0e-5)) as f32;
        Some((yaw, drive, speed * up * 0.1))
    }
}

impl MobMind for FishMind {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let swims = world.water(block_of(senses.feet));
        self.body.see(senses.feet, senses.players);
        (self.body.hurt, self.body.walking) = (senses.hurt, self.path.is_some());
        self.age = self.age.saturating_add(1);
        if !swims {
            (self.path, self.body.wanted) = (None, None);
        } else if is_full_tick(self.age, self.spread) {
            self.goals.tick(&mut self.body);
        } else {
            self.goals.tick_running(&mut self.body, false);
        }
        if swims {
            self.plan(&senses, world);
        }
        let step = self.steer(&senses);
        let walks = step.is_some();
        let (yaw, drive, lift) = step.unwrap_or_else(|| (senses.yaw, Drive::default(), 0.0));
        // Its eyes under water, it holds itself up against its own sinking.
        let [x, y, z] = senses.feet;
        let eyes = block_of([x, y + f64::from(senses.size[2]), z]);
        let buoyancy = if world.water(eyes) { 0.005 } else { 0.0 };
        let eye_y = y + f64::from(senses.size[2]);
        let (yaw, head) = self.head.turn(&senses, None, eye_y, yaw, walks);
        MobAction {
            hop: None,
            yaw,
            head,
            drive,
            flight: Some(lift + buoyancy),
            bites: false,
            mate: None,
            lays: false,
            teleport: None,
            enter: None,
            gathered: false,
            graze: None,
            jet: None,
            curl: None,
            fuse: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use orewyn_shared::world::mobs::MobPlayer;

    use super::*;

    #[test]
    fn a_fish_that_is_swimming_still_flees_a_player_who_comes() {
        let mut mind = FishMind::new(0);
        mind.body.walking = true;
        let mut stroll = Stroll::new(1.0);
        let mut avoid = Avoid::default();
        let near = MobPlayer {
            harmless: false,
            id: 1,
            feet: [3.0, 0.0, 0.0],
            eye_y: 1.6,
            held: [None, None],
            frightening: false,
        };
        mind.body.see([0.0; 3], &[near]);

        // As the selector takes over: asks, stops the other goal, starts.
        assert!(avoid.can_use(&mut mind.body));
        stroll.stop(&mut mind.body);
        avoid.start(&mut mind.body);

        assert!(matches!(mind.body.wanted, Some(Wanted::Stroll(..))));
    }
}
