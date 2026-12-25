//! A squid, as `Squid` of 26.4.1: its tentacles beat, each stroke pushes it the way it
//! wants and it glides until the next. Hurt in water, it swims from the player who did it.
//!
//! `ponytail:` it rests only when no player is near enough to run it, not after
//! `getNoActionTime` of 100 ticks. Upgrade path: the no action time of spawned mobs.

use std::f32::consts::{PI, TAU};

use orewyn_shared::ai::block_of;
use orewyn_shared::world::mobs::{Jet, MobAction, MobMind, MobSenses, MobWorld};
use orewyn_shared::world::physics::Drive;
use orewyn_shared::world::ticks::TickRandom;

/// `SquidRandomMovementGoal`: one chance in this many ticks of a new way.
const TURNS: u32 = 50;
/// `SquidFleeGoal`: how near the attacker must be, and the speed, which falls off from
/// this far away.
const FEARS: f64 = 10.0;
const FLEE: f64 = 3.0;
const EASES: f64 = 5.0;

/// The mind of one squid.
#[derive(Debug)]
pub struct SquidMind {
    random: TickRandom,
    /// Where the tentacles are in their stroke, of a turn, and how fast they beat.
    beat: f32,
    pace: f32,
    /// The velocity of the next strokes.
    way: [f64; 3],
}

impl SquidMind {
    /// The mind of a new squid.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        let mut random = TickRandom::new(&[seed]);
        let pace = pace(&mut random);
        Self {
            random,
            beat: 0.0,
            pace,
            way: [0.0; 3],
        }
    }

    /// Chooses the velocity of its strokes.
    fn choose(&mut self, senses: &MobSenses<'_>, world: &dyn MobWorld, swims: bool) {
        let rests = self.way.iter().map(|v| v * v).sum::<f64>() <= 1.0e-5;
        if !swims || rests || self.random.next_below(TURNS) == 0 {
            let turn = unit(&mut self.random) * TAU;
            let rise = unit(&mut self.random) * 0.2 - 0.1;
            let way = [turn.cos() * 0.2, rise, turn.sin() * 0.2];
            self.way = way.map(f64::from);
        }
        if let Some(from) = senses.threat.filter(|_| swims) {
            self.flee(senses.feet, from, world);
        }
    }

    fn flee(&mut self, feet: [f64; 3], from: [f64; 3], world: &dyn MobWorld) {
        let off: [f64; 3] = std::array::from_fn(|i| feet[i] - from[i]);
        let far = off.iter().map(|v| v * v).sum::<f64>().sqrt();
        let at = block_of(std::array::from_fn(|i| feet[i] + off[i]));
        let water = world.water(at);
        if far >= FEARS || (!water && world.solid(at)) {
            return;
        }
        let speed = FLEE - (far - EASES).max(0.0) / EASES;
        let mut way = off.map(|v| v * speed / 20.0);
        if !water {
            way[1] -= off[1] * speed / 20.0;
        }
        self.way = way;
    }

    /// Beats the tentacles on by a tick. Out of water they only beat.
    fn beat(&mut self, swims: bool) -> Option<Jet> {
        self.beat += self.pace;
        if self.beat > TAU {
            self.beat -= TAU;
            if self.random.next_below(10) == 0 {
                self.pace = pace(&mut self.random);
            }
            return Some(Jet::Starts);
        }
        let jet = if self.beat >= PI {
            Some(Jet::Glide)
        } else {
            (self.beat > PI * 0.75).then_some(Jet::Push(self.way))
        };
        jet.filter(|_| swims)
    }
}

/// From 0 up to 1.
fn unit(random: &mut TickRandom) -> f32 {
    f32::from(u16::try_from(random.next_below(1000)).unwrap_or_default()) / 1000.0
}

/// How far a new squid's tentacles go each tick.
fn pace(random: &mut TickRandom) -> f32 {
    0.2 / (unit(random) + 1.0)
}

/// Turns the body a tenth of the way to where it swims.
fn face(yaw: f32, way: [f64; 3]) -> f32 {
    if way[0].hypot(way[2]) < 1.0e-5 {
        return yaw;
    }
    #[expect(clippy::cast_possible_truncation, reason = "degrees")]
    let wanted = -(way[0].atan2(way[2]).to_degrees()) as f32;
    let off = (wanted - yaw + 180.0).rem_euclid(360.0) - 180.0;
    yaw + off * 0.1
}

impl MobMind for SquidMind {
    fn tick(&mut self, senses: MobSenses<'_>, world: &mut dyn MobWorld) -> MobAction {
        let swims = world.water(block_of(senses.feet));
        self.choose(&senses, world, swims);
        let jet = self.beat(swims);
        let yaw = if swims {
            face(senses.yaw, self.way)
        } else {
            senses.yaw
        };
        MobAction {
            yaw,
            head: [yaw, 0.0],
            drive: Drive::default(),
            flight: None,
            mate: None,
            lays: false,
            teleport: None,
            enter: None,
            gathered: false,
            graze: None,
            jet,
            hop: None,
            curl: None,
            fuse: None,
            bites: false,
        }
    }
}
