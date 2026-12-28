//! The mob itself: what it is, what it chooses and how it walks. Nothing here calls the host.

use orewyn::mobs::goals::{Flag, Flags, Goal, GoalSelector, is_full_tick};
use orewyn::mobs::{AiRandom, Drive, MobDrive, TickRandom, Walk, block_of};
use orewyn::prelude::*;

// What this mob is: the vanilla type it looks like, and its own numbers.
pub const LOOKS: &str = "silverfish";
pub const WIDTH: f32 = 0.4;
pub const HEIGHT: f32 = 0.3;
const SPEED: f32 = 0.25;
/// It goes after a player within this many blocks.
pub const CHASE: f64 = 16.0;
/// With no player this near it goes, as a vanilla monster does.
pub const DESPAWN: f32 = 128.0;
/// How often it looks around and asks for a new path, in ticks.
pub const THINK: u64 = 10;

/// What the goals of one worm see, and where they want it to go.
pub struct Mind {
    pub at: Vec3,
    pub player: Option<Vec3>,
    pub wants: Option<BlockPos>,
    random: TickRandom,
}

/// Goes to the player it smells.
struct Chase;

impl Goal<Mind> for Chase {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }
    fn can_use(&mut self, mind: &mut Mind) -> bool {
        mind.player.is_some()
    }
    fn tick(&mut self, mind: &mut Mind) {
        mind.wants = mind.player.map(block_of);
    }
    fn stop(&mut self, mind: &mut Mind) {
        mind.wants = None;
    }
}

/// Now and then crawls somewhere near, for a while.
#[derive(Default)]
struct Wander {
    left: u32,
}

impl Goal<Mind> for Wander {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }
    fn can_use(&mut self, mind: &mut Mind) -> bool {
        mind.random.below(60) == 0
    }
    fn can_continue(&mut self, _mind: &mut Mind) -> bool {
        self.left > 0
    }
    fn start(&mut self, mind: &mut Mind) {
        let BlockPos { x, y, z } = block_of(mind.at);
        let mut aside = || i32::try_from(mind.random.below(11)).unwrap_or(0) - 5;
        mind.wants = Some(BlockPos::new(x + aside(), y, z + aside()));
        self.left = 40;
    }
    fn tick(&mut self, _mind: &mut Mind) {
        self.left = self.left.saturating_sub(1);
    }
    fn stop(&mut self, mind: &mut Mind) {
        mind.wants = None;
    }
}

pub struct Worm {
    pub number: u32,
    /// Who asked for it; `None` when the spawn cycle made it.
    pub owner: Option<PlayerHandle>,
    goals: GoalSelector<Mind>,
    pub mind: Mind,
    pub walk: Option<Walk>,
}

impl Worm {
    pub fn new(number: u32, owner: Option<PlayerHandle>) -> Self {
        let mut goals = GoalSelector::default();
        goals.add(1, Chase);
        goals.add(2, Wander::default());
        let random = TickRandom::new(&[u64::from(number)]);
        let mind = Mind {
            at: Vec3::default(),
            player: None,
            wants: None,
            random,
        };
        Self {
            number,
            owner,
            goals,
            mind,
            walk: None,
        }
    }

    /// One tick: choose, and answer what steers it until the next one.
    pub fn live(&mut self, age: u32, yaw: f32) -> MobDrive {
        if is_full_tick(age, self.number) {
            self.goals.tick(&mut self.mind);
        } else {
            self.goals.tick_running(&mut self.mind, false);
        }
        if self.mind.wants.is_none() {
            self.walk = None;
        }
        let step = self
            .walk
            .as_mut()
            .and_then(|w| w.steer(self.mind.at, WIDTH, SPEED));
        let (yaw, drive) = step.unwrap_or((yaw, Drive::default()));
        MobDrive {
            number: self.number,
            yaw,
            drive,
        }
    }
}
