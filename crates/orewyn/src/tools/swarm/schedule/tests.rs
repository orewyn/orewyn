use proptest::prelude::*;

use super::*;
use crate::tools::swarm::load::Arrival;

fn behaviours() -> BTreeMap<String, Behaviour> {
    let idle = "format = 1\nid = \"idle\"\nsteps = [{ at = 0, do = \"join\" }]";
    let churn = "format = 1\nid = \"churn\"\nsteps = [{ at = 0, do = \"join\" }, { at = 20, do = \"leave\" }, { at = 21, do = \"repeat\" }]";
    let chatty = "format = 1\nid = \"chatty\"\nsteps = [{ at = 0, do = \"join\" }, { at = 5, do = \"send\", packet = \"move-pos\", every = 2, until = 30, burst = 2 }, { at = 5, do = \"move\", every = 5 }]";
    [idle, churn, chatty]
        .iter()
        .map(|t| {
            let b = Behaviour::parse(t).unwrap();
            (b.id.clone(), b)
        })
        .collect()
}

fn load(behaviour: &str, arrive: Arrival, seed: u64) -> Load {
    Load {
        behaviour: behaviour.to_owned(),
        arrive,
        burst: None,
        seed,
        ticks: 100,
    }
}

const RAMP: Arrival = Arrival::Ramp { over_ticks: 40 };
const fn jitter(window_ticks: u32) -> Arrival {
    Arrival::SeededJitter { window_ticks }
}

#[test]
fn churn_joins_leaves_and_starts_over() {
    let s = load("churn", Arrival::AtOnce, 1);
    let plan = &Schedule::build(&s, &behaviours(), 1).unwrap().plans[0];
    let ticks: Vec<u32> = plan.actions.iter().map(|(t, _)| *t).collect();
    assert_eq!(&ticks[..5], &[0, 20, 21, 41, 42]);
    assert_eq!(plan.actions[2].1, Action::Join { cycle: 1 });
    assert_eq!(plan.name(1), "b0c1");
}

#[test]
fn ramp_spreads_arrivals_and_actions_stay_in_the_run() {
    let s = load("idle", RAMP, 1);
    let sch = Schedule::build(&s, &behaviours(), 4).unwrap();
    let arrivals: Vec<u32> = sch.plans.iter().map(|p| p.actions[0].0).collect();
    assert_eq!(arrivals, [0, 10, 20, 30]);
    let late = load("chatty", RAMP, 1);
    let sch = Schedule::build(&late, &behaviours(), 4).unwrap();
    assert!(
        sch.plans
            .iter()
            .all(|p| p.actions.iter().all(|(t, _)| *t <= 100))
    );
}

#[test]
fn another_seed_gives_another_schedule() {
    let a = Schedule::build(&load("chatty", jitter(20), 1), &behaviours(), 8).unwrap();
    let b = Schedule::build(&load("chatty", jitter(20), 2), &behaviours(), 8).unwrap();
    assert_ne!(a.hash(), b.hash());
}

#[test]
fn an_unknown_behaviour_is_an_error() {
    let s = load("nobody", Arrival::AtOnce, 1);
    assert!(Schedule::build(&s, &behaviours(), 1).is_err());
}

proptest! {
    /// A schedule is a pure function of the load, the count and the index.
    #[test]
    fn schedules_are_pure(seed in any::<u64>(), size in 1u64..40) {
        let s = load("chatty", jitter(30), seed);
        let a = Schedule::build(&s, &behaviours(), size).unwrap();
        let b = Schedule::build(&s, &behaviours(), size).unwrap();
        prop_assert_eq!(a.hash(), b.hash());
        prop_assert_eq!(&a, &b);
        // A player does not depend on the size of the swarm.
        let bigger = Schedule::build(&s, &behaviours(), size + 5).unwrap();
        let jitter_free = load("chatty", Arrival::AtOnce, seed);
        let x = Schedule::build(&jitter_free, &behaviours(), size).unwrap();
        let y = Schedule::build(&jitter_free, &behaviours(), size + 5).unwrap();
        prop_assert_eq!(&*x.plans, &y.plans[..x.plans.len()]);
        prop_assert!(bigger.plans.len() > a.plans.len());
    }
}
