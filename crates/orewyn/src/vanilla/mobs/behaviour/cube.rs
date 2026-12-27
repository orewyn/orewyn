//! A slime or magma cube, as in vanilla 26.4.1: it moves only by jumps, turns to a player that
//! it goes for and else now and then another way, and hurts whom it touches.
//!
//! `ponytail:` it does not give up a target after 300 ticks, and jumps no higher in lava.
//! Upgrade path: the timer of the goal, and lava in `vanilla:physics`.

use orewyn_shared::ai::block_of;
use orewyn_shared::world::mobs::{MobAction, MobAttack, MobMind, MobSenses, MobTarget, MobWorld};
use orewyn_shared::world::physics::Drive;
use orewyn_shared::world::ticks::TickRandom;

use super::anger::reaches;

/// The shortest wait between two jumps, and how much longer it may be.
const WAIT: u32 = 10;
const SPREAD: u32 = 20;
/// The wait of a magma cube is this many times as long, and of one that goes for a player a
/// third.
const MAGMA_WAIT: u32 = 4;
const EAGER: u32 = 3;
/// The ticks between two new ways of one that goes for nobody.
const TURN: u32 = 40;
const TURN_SPREAD: u32 = 60;
/// How far up or down it notices a target.
const SIGHT_Y: f64 = 4.0;
/// The width of the smallest one.
const SMALLEST: f32 = 0.52;

/// The mind of one slime or magma cube.
#[derive(Debug)]
pub struct CubeMind {
    magma: bool,
    random: TickRandom,
    /// The ticks until it jumps again.
    wait: u32,
    /// The ticks until it takes another way, and that way.
    turns_in: u32,
    way: f32,
}

impl CubeMind {
    /// The mind of a new slime, or of a new magma cube when `magma`.
    #[must_use]
    pub fn new(magma: bool, seed: u64) -> Self {
        Self {
            magma,
            random: TickRandom::new(&[seed]),
            wait: 0,
            turns_in: 0,
            way: 0.0,
        }
    }

    /// Where it faces: at `target`, else the way that it wandered off.
    fn face(&mut self, feet: [f64; 3], target: Option<[f64; 3]>) -> f32 {
        self.turns_in = self.turns_in.saturating_sub(1);
        if let Some(at) = target {
            #[expect(clippy::cast_possible_truncation, reason = "an angle in degrees")]
            let yaw = (at[2] - feet[2]).atan2(at[0] - feet[0]).to_degrees() as f32;
            self.way = yaw - 90.0;
        } else if self.turns_in == 0 {
            self.turns_in = TURN + self.random.next_below(TURN_SPREAD);
            let degrees = u16::try_from(self.random.next_below(360)).unwrap_or_default();
            self.way = f32::from(degrees);
        }
        self.way
    }

    /// Whether it starts a jump now.
    fn jumps(&mut self, eager: bool) -> bool {
        if self.wait > 0 {
            self.wait -= 1;
            return false;
        }
        let mut wait = WAIT + self.random.next_below(SPREAD);
        if self.magma {
            wait *= MAGMA_WAIT;
        }
        self.wait = if eager { wait / EAGER } else { wait };
        true
    }
}

impl MobMind for CubeMind {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let feet = senses.feet;
        let target = senses
            .target
            .filter(|at| (at[1] - feet[1]).abs() <= SIGHT_Y);
        let yaw = self.face(feet, target);
        let size = (senses.size[0] / SMALLEST).round();
        let speed = 0.2 + 0.1 * size;
        let jumps = senses.on_ground && self.jumps(target.is_some());
        let moves = jumps || !senses.on_ground;
        let drive = Drive {
            ahead: if moves { speed } else { 0.0 },
            speed: if moves { speed } else { 0.0 },
            jump: jumps || world.water(block_of(feet)),
            floats: true,
            ..Drive::default()
        };
        // The smallest slime touches without harm; the kernel gives it no damage.
        let bites = target.is_some_and(|at| reaches(feet, senses.size, at));
        MobAction {
            drive,
            // The kernel sounds the jump.
            hop: jumps.then_some(0.0),
            target: MobTarget::Keep,
            attack: bites.then_some(MobAttack::Bite),
            ..MobAction::facing(yaw)
        }
    }
}
