//! What vanilla draws at random, so that the recorded cases cannot hold it.

use orewyn_shared::ai::AiRandom;
use orewyn_shared::ai::brain::{Behaviour, Brain, Control, Gate, Mind, Order, Policy, Schedule};
use orewyn_shared::ai::goals::{Goal, GoalSelector, is_full_tick, reduced_tick_delay};
use orewyn_shared::world::ticks::TickRandom;

/// Notes its number in the context each time it starts.
struct Note(u32, (u32, u32));

impl Behaviour<u8, (), u8, Vec<u32>> for Note {
    fn duration(&self) -> (u32, u32) {
        self.1
    }
    fn can_start(&mut self, _: &mut Vec<u32>, _: &Mind<u8, (), u8>) -> bool {
        true
    }
    fn start(&mut self, log: &mut Vec<u32>, _: &mut Mind<u8, (), u8>) {
        log.push(self.0);
    }
    fn can_continue(&mut self, _: &mut Vec<u32>, _: &Mind<u8, (), u8>) -> bool {
        true
    }
}

fn brain(control: impl Into<Control<u8, (), u8, Vec<u32>>>) -> Brain<u8, (), u8, Vec<u32>> {
    let mut brain = Brain::new(0);
    brain.add_activity(0, &[], &[], [(0, control.into())]);
    brain.use_default_activity();
    brain
}

/// The ticks until each of the first `starts` starts.
fn starts_at(brain: &mut Brain<u8, (), u8, Vec<u32>>, starts: usize) -> (Vec<i64>, Vec<u32>) {
    let mut random = TickRandom::new(&[7]);
    let (mut log, mut times) = (Vec::new(), Vec::new());
    for time in 0..100_000 {
        let before = log.len();
        brain.tick(&mut log, &mut random, time);
        if log.len() > before {
            times.push(time);
        }
        if times.len() == starts {
            break;
        }
    }
    (times, log)
}

#[test]
fn a_shuffled_gate_favours_the_higher_weight() {
    let gate = Gate::new(Order::Shuffled, Policy::RunOne)
        .with(1, Control::new(Note(1, (1, 1))))
        .with(3, Control::new(Note(3, (1, 1))));
    let (_, log) = starts_at(&mut brain(gate), 4000);
    let heavy = log.iter().filter(|n| **n == 3).count();
    assert!((2800..3200).contains(&heavy), "{heavy} of 4000");
}

#[test]
fn a_duration_is_drawn_between_its_bounds() {
    let (times, _) = starts_at(&mut brain(Control::new(Note(0, (2, 5)))), 200);
    // It runs from its start to its end time, and starts again on the next tick.
    let runs: Vec<i64> = times.windows(2).map(|w| w[1] - w[0] - 2).collect();
    assert!(runs.iter().all(|run| (2..=5).contains(run)), "{runs:?}");
    assert!((2..=5).all(|run| runs.contains(&run)), "{runs:?}");
}

#[test]
fn a_tick_random_stays_below_its_bound() {
    let mut random = TickRandom::new(&[1]);
    assert!((0..100).all(|_| AiRandom::below(&mut random, 3) < 3));
    assert_eq!(AiRandom::below(&mut random, 0), 0);
}

/// A goal that always runs and counts its stops.
struct Always;

impl Goal<u32> for Always {
    fn can_use(&mut self, _: &mut u32) -> bool {
        true
    }
    fn stop(&mut self, stops: &mut u32) {
        *stops += 1;
    }
}

#[test]
fn a_removed_goal_is_stopped() {
    let mut selector = GoalSelector::default();
    let goal = selector.add(1, Always);
    let mut stops = 0;
    selector.tick(&mut stops);
    assert!(selector.is_running(goal));
    assert_eq!(selector.running().count(), 1);
    selector.remove(goal, &mut stops);
    assert_eq!((stops, selector.running().count()), (1, 0));
}

#[test]
fn half_of_the_mobs_choose_goals_in_a_tick() {
    assert!(is_full_tick(0, 1) && is_full_tick(1, 0));
    assert!(is_full_tick(4, 2) && !is_full_tick(4, 3));
    assert_eq!((reduced_tick_delay(3), reduced_tick_delay(4)), (2, 2));
}

#[test]
fn a_schedule_without_keyframes_has_no_activity() {
    assert_eq!(Schedule::<u8>::new(Vec::new()).at(5), None);
}

#[test]
fn extreme_durations_and_weights_do_not_overflow() {
    let gate = Gate::new(Order::Shuffled, Policy::RunOne)
        .with(u32::MAX, Control::new(Note(1, (60, u32::MAX))))
        .with(u32::MAX, Control::new(Note(2, (u32::MAX, 0))));
    let (times, _) = starts_at(&mut brain(gate), 1);
    assert_eq!(times, [0]);
}
