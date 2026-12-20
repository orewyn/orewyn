use proptest::prelude::*;

use super::*;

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

fn scenario(behaviour: &str, arrive: &str, seed: u64) -> Scenario {
    Scenario::parse(&format!(
        "format = 1\nid = \"t\"\nstressor = \"t\"\nunit = \"p\"\nseed = {seed}\nsizes = [4]\n\
         gate-sizes = [4]\nwarmup-ticks = 10\nticks = 90\nrepeats = 1\n\
         [instance]\nconfig = \"x\"\n[[group]]\ncount = \"size\"\narrive = {arrive}\nbehaviour = \"{behaviour}\"\n"
    ))
    .unwrap()
}

#[test]
fn churn_joins_leaves_and_starts_over() {
    let s = scenario("churn", "{ pattern = \"at-once\" }", 1);
    let plan = &Schedule::build(&s, &behaviours(), 1).unwrap().plans[0];
    let ticks: Vec<u32> = plan.actions.iter().map(|(t, _)| *t).collect();
    assert_eq!(&ticks[..5], &[0, 20, 21, 41, 42]);
    assert_eq!(plan.actions[2].1, Action::Join { cycle: 1 });
    assert_eq!(plan.name(1), "b0p0c1");
}

#[test]
fn ramp_spreads_arrivals_and_actions_stay_in_the_run() {
    let s = scenario("idle", "{ pattern = \"ramp\", over-ticks = 40 }", 1);
    let sch = Schedule::build(&s, &behaviours(), 4).unwrap();
    let arrivals: Vec<u32> = sch.plans.iter().map(|p| p.actions[0].0).collect();
    assert_eq!(arrivals, [0, 10, 20, 30]);
    let late = scenario("chatty", "{ pattern = \"ramp\", over-ticks = 40 }", 1);
    let sch = Schedule::build(&late, &behaviours(), 4).unwrap();
    assert!(
        sch.plans
            .iter()
            .all(|p| p.actions.iter().all(|(t, _)| *t <= 100))
    );
}

#[test]
fn another_seed_gives_another_schedule() {
    let a = Schedule::build(
        &scenario(
            "chatty",
            "{ pattern = \"seeded-jitter\", window-ticks = 20 }",
            1,
        ),
        &behaviours(),
        8,
    )
    .unwrap();
    let b = Schedule::build(
        &scenario(
            "chatty",
            "{ pattern = \"seeded-jitter\", window-ticks = 20 }",
            2,
        ),
        &behaviours(),
        8,
    )
    .unwrap();
    assert_ne!(a.hash(), b.hash());
}

#[test]
fn an_unknown_behaviour_is_an_error() {
    let s = scenario("nobody", "{ pattern = \"at-once\" }", 1);
    assert!(Schedule::build(&s, &behaviours(), 1).is_err());
}

proptest! {
    /// A schedule is a pure function of scenario, seed, size and index.
    #[test]
    fn schedules_are_pure(seed in any::<u64>(), size in 1u64..40) {
        let s = scenario("chatty", "{ pattern = \"seeded-jitter\", window-ticks = 30 }", seed);
        let a = Schedule::build(&s, &behaviours(), size).unwrap();
        let b = Schedule::build(&s, &behaviours(), size).unwrap();
        prop_assert_eq!(a.hash(), b.hash());
        prop_assert_eq!(&a, &b);
        // A player does not depend on the size of the swarm.
        let bigger = Schedule::build(&s, &behaviours(), size + 5).unwrap();
        let jitter_free = scenario("chatty", "{ pattern = \"at-once\" }", seed);
        let x = Schedule::build(&jitter_free, &behaviours(), size).unwrap();
        let y = Schedule::build(&jitter_free, &behaviours(), size + 5).unwrap();
        prop_assert_eq!(&x.plans[..], &y.plans[..x.plans.len()]);
        prop_assert!(bigger.plans.len() > a.plans.len());
    }
}
