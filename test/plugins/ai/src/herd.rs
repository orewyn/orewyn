//! A herd of mobs that choose what to do with the AI engine. The test plugin runs it in
//! WebAssembly and the benchmark `ai` runs the same file natively.

use alloc::vec::Vec;

use orewyn_shared::ai::brain::{Behaviour, Brain, Control, Memories, MemoryStatus, Mind, Sensor};
use orewyn_shared::ai::goals::{Flag, Flags, Goal, GoalSelector, is_full_tick};
use orewyn_shared::world::ticks::TickRandom;

/// What one mob sees: its number and the time.
pub struct Sight {
    mob: u32,
    tick: u32,
    done: u64,
}

impl Sight {
    /// Changes every few ticks, and not for every mob at once.
    fn mood(&self) -> u32 {
        (self.tick.wrapping_add(self.mob.wrapping_mul(7)) / 16) % 16
    }
}

struct Wants {
    flags: Flags,
    moods: u16,
}

impl Goal<Sight> for Wants {
    fn flags(&self) -> Flags {
        self.flags
    }
    fn can_use(&mut self, sight: &mut Sight) -> bool {
        self.moods & (1 << sight.mood()) != 0
    }
    fn tick(&mut self, sight: &mut Sight) {
        sight.done += 1;
    }
}

/// Six goals, as a plain vanilla monster has about.
fn goals() -> GoalSelector<Sight> {
    let mut selector = GoalSelector::default();
    let all: [(i32, &[Flag], u16); 6] = [
        (0, &[Flag::Jump], 0b0000_0000_0000_0011),
        (1, &[Flag::Move], 0b0000_0000_0001_1000),
        (2, &[Flag::Move, Flag::Look], 0b0000_1111_0000_0000),
        (5, &[Flag::Move], 0b1111_1111_1111_0000),
        (6, &[Flag::Look], 0b0101_0101_0101_0101),
        (6, &[Flag::Look], 0b1111_1111_1111_1111),
    ];
    for (priority, flags, moods) in all {
        let flags = Flags::of(flags);
        selector.add(priority, Wants { flags, moods });
    }
    selector
}

const SEEN: usize = 0;
const HOME: usize = 1;

struct Eyes;

impl Sensor<usize, (), Sight> for Eyes {
    fn memories(&self) -> &[usize] {
        &[SEEN]
    }
    fn sense(&mut self, sight: &mut Sight, memories: &mut Memories<usize, ()>) {
        if sight.mood() < 4 {
            memories.set(SEEN, ());
        } else {
            memories.erase(SEEN);
        }
    }
}

struct Act(&'static [(usize, MemoryStatus)]);

impl Behaviour<usize, (), u8, Sight> for Act {
    fn requires(&self) -> &[(usize, MemoryStatus)] {
        self.0
    }
    fn can_continue(&mut self, sight: &mut Sight, _: &Mind<usize, (), u8>) -> bool {
        sight.mood().is_multiple_of(2)
    }
    fn tick(&mut self, sight: &mut Sight, _: &mut Mind<usize, (), u8>) {
        sight.done += 1;
    }
}

const CORE: u8 = 0;
const IDLE: u8 = 1;
const FIGHT: u8 = 2;

type Mob = Brain<usize, (), u8, Sight>;

fn brain(random: &mut TickRandom) -> Mob {
    let mut brain = Brain::new(IDLE);
    brain.set_core_activities(&[CORE]);
    brain.memories.register(HOME);
    brain.add_sensor(Eyes, random);
    let act = |requires| Control::new(Act(requires));
    brain.add_activity(CORE, &[], &[], [(0, act(&[])), (0, act(&[]))]);
    let idle = [(1, act(&[(SEEN, MemoryStatus::Absent)])), (2, act(&[]))];
    brain.add_activity(IDLE, &[], &[], idle);
    let seen = &[(SEEN, MemoryStatus::Present)];
    brain.add_activity(FIGHT, seen, &[], [(1, act(seen)), (2, act(seen))]);
    brain.use_default_activity();
    brain
}

/// The herd: every mob has its goals or its brain, and its own random source.
pub enum Herd {
    /// Mobs that run goal selectors.
    Goals(Vec<GoalSelector<Sight>>),
    /// Mobs that run brains.
    Brains(Vec<(Mob, TickRandom)>),
}

impl Herd {
    /// `mobs` mobs with goals.
    pub fn goals(mobs: u32) -> Self {
        Self::Goals((0..mobs).map(|_| goals()).collect())
    }

    /// `mobs` mobs with brains.
    pub fn brains(mobs: u32) -> Self {
        Self::Brains(
            (0..mobs)
                .map(|mob| {
                    let mut random = TickRandom::new(&[u64::from(mob)]);
                    (brain(&mut random), random)
                })
                .collect(),
        )
    }

    /// One tick of every mob; answers how often a goal or behaviour ticked.
    pub fn tick(&mut self, tick: u32) -> u64 {
        let mut done = 0;
        match self {
            Self::Goals(mobs) => {
                for (mob, selector) in (0..).zip(mobs) {
                    let mut sight = Sight { mob, tick, done: 0 };
                    if is_full_tick(tick, mob) {
                        selector.tick(&mut sight);
                    } else {
                        selector.tick_running(&mut sight, false);
                    }
                    done += sight.done;
                }
            }
            Self::Brains(mobs) => {
                for (mob, (brain, random)) in (0..).zip(mobs) {
                    let mut sight = Sight { mob, tick, done: 0 };
                    brain.set_active_activity_to_first_valid(&[FIGHT, IDLE]);
                    brain.tick(&mut sight, random, i64::from(tick));
                    done += sight.done;
                }
            }
        }
        done
    }
}
