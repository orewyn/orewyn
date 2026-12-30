//! The way of one animal: the path that a goal asked for, and the steps along it.

use super::block_of;
use orewyn_shared::ai::Walk;
use orewyn_shared::world::mobs::{MobSenses, MobWorld};
use orewyn_shared::world::paths::{FoundPath, PathMode, PathQuery};
use orewyn_shared::world::physics::Drive;

use super::{Mind, Wanted, ground, hover};

/// How long a path may be: the `follow_range` attribute.
pub(super) const FOLLOW_RANGE: f32 = 16.0;
/// A path that is not walked in this many ticks is given up.
pub(super) const STUCK: u32 = 200;
/// The ticks between two paths to someone who moves.
const REPATH: u32 = 10;

/// The path that a mob walks.
pub(super) struct Path {
    pub(super) walk: Walk,
    pub(super) speed: f32,
    target: [i32; 3],
    /// Whether it leads to someone, and not to a place of a stroll.
    follows: bool,
    pub(super) age: u32,
}

impl Path {
    /// The walk of `found`, which leads to the place `target`.
    pub(super) fn new(found: &FoundPath, speed: f32, target: [i32; 3]) -> Self {
        Self {
            walk: Walk::new(found),
            speed,
            target,
            follows: false,
            age: 0,
        }
    }
}

impl Mind {
    /// Finds the path that a goal asked for.
    pub(super) fn plan(&mut self, senses: &MobSenses<'_>, world: &mut dyn MobWorld) {
        let in_water = world.water(block_of(senses.feet.into()).into());
        // A mob that falls waits for the ground.
        let flies = self.flight.is_some();
        if !flies && !senses.on_ground && !in_water {
            return;
        }
        let wanted = self.body.wanted.take();
        if wanted.is_some() {
            self.straight = None;
        }
        let (targets, speed, follows) = match wanted {
            None => return,
            // A jump is taken before this.
            Some(Wanted::Stay | Wanted::Teleport(_)) => return self.path = None,
            Some(Wanted::Straight(to, speed)) => {
                (self.path, self.straight) = (None, Some((to, speed)));
                return;
            }
            Some(Wanted::Stroll(targets, speed)) => {
                let stands = targets.into_iter().find_map(|t| ground::standing(world, t));
                (stands, speed, false)
            }
            Some(Wanted::Hover(targets)) => (hover::spot(world, &targets), 1.0, false),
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
            let mode = if flies { PathMode::Fly } else { PathMode::Walk };
            let mut query = PathQuery::new(0, mode, senses.feet, width, height, target);
            (query.follow_range, query.can_float) = (self.follow_range, !flies);
            query.can_open_doors = senses.breaks_doors;
            if flies {
                query.costs.push(("water".to_owned(), -1.0));
                query.seed = u64::from(self.body.random.next_below(u32::MAX));
            }
            (query.on_ground, query.in_water) = (senses.on_ground, in_water);
            let found = world.find_path(&query)?;
            Some(Path {
                follows,
                ..Path::new(&found, speed, target)
            })
        });
    }

    /// Where a goal asked to jump to, if there is a place to stand.
    pub(super) fn jump(&mut self, world: &dyn MobWorld) -> Option<[f64; 3]> {
        let Some(Wanted::Teleport(places)) = &self.body.wanted else {
            return None;
        };
        let to = ground::landing(world, places)?;
        (self.body.wanted, self.path, self.straight) = (None, None, None);
        Some(to)
    }

    pub(super) fn walk(&mut self, senses: &MobSenses<'_>) -> Option<(f32, Drive)> {
        if let Some((to, speed)) = self.straight {
            return Some(self.straight_to(senses, to, speed));
        }
        let path = self.path.as_mut()?;
        path.age += 1;
        // The flying speed in the air, the walking speed on the ground.
        let speed = match self.flight {
            Some(flying) if !senses.on_ground => flying,
            _ => self.speed,
        } * path.speed;
        let step = (path.age < STUCK)
            .then(|| path.walk.steer(senses.feet, senses.size[0], speed))
            .flatten();
        if step.is_none() {
            self.path = None;
        }
        step
    }

    /// The inputs that take a mob that flies straight to `to`.
    fn straight_to(&self, senses: &MobSenses<'_>, to: [f64; 3], speed: f32) -> (f32, Drive) {
        let feet = <[f64; 3]>::from(senses.feet);
        let [x, y, z] = std::array::from_fn(|i| to[i] - feet[i]);
        #[allow(clippy::cast_possible_truncation, reason = "an angle and a part of 1")]
        let (yaw, climb) = (
            z.atan2(x).to_degrees() as f32 - 90.0,
            (y * 10.0).clamp(-1.0, 1.0) as f32,
        );
        let speed = self.flight.unwrap_or(self.speed) * speed;
        let drive = Drive {
            side: 0.0,
            ahead: speed,
            speed,
            jump: false,
            floats: true,
            flight: None,
        };
        (yaw, drive.flying(climb))
    }
}
