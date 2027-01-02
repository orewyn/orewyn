//! The median of each step of a tick, for the idle and the walking case, as a
//! table and as one line of JSON.

use std::collections::{BTreeMap, BTreeSet};

use orewyn::model::Fed;
use orewyn::plugin::host::Headless;

use super::common::{step, temp};
use super::walk::{act, act_near};
use super::{LOADS, TICKS, WARM_UP, host_of, join, package};

type Steps = BTreeMap<&'static str, u64>;

/// The middle of `values`, in µs.
fn median(mut values: Vec<u64>) -> f64 {
    values.sort_unstable();
    values[values.len() / 2] as f64 / 1e3
}

/// The median tick and the median of each step, in µs. A tick that does not run a step
/// counts as 0 for it.
fn medians(
    players: usize,
    between: fn(&Headless, &mut [Fed], usize),
) -> (f64, BTreeMap<&'static str, f64>) {
    let dir = temp("steps");
    let mut host = host_of(&dir, package(&LOADS[1].plugin));
    let mut queues = join(&host, players);
    let (mut ticks, mut steps) = (Vec::new(), Vec::<Steps>::new());
    for tick in 0..WARM_UP + TICKS {
        between(&host, &mut queues, tick);
        let _ = host.stepper.stats().steps().take();
        let took = step(&mut host);
        if tick >= WARM_UP {
            ticks.push(u64::try_from(took.as_nanos()).unwrap());
            steps.push(host.stepper.stats().steps().take());
        }
    }
    let _ = std::fs::remove_dir_all(dir);
    let names: BTreeSet<&str> = steps.iter().flat_map(|t| t.keys().copied()).collect();
    let medians = names.into_iter().map(|name| {
        let each = steps.iter().map(|t| t.get(name).copied().unwrap_or(0));
        (name, median(each.collect()))
    });
    (median(ticks), medians.collect())
}

fn print(label: &str, players: usize, between: fn(&Headless, &mut [Fed], usize)) {
    let (tick, steps) = medians(players, between);
    println!("  {label}: {tick:.1} us a tick");
    for (name, took) in &steps {
        println!("    {name:<52} {took:>8.1} us");
    }
    let json = serde_json::json!({"load": label, "tick_us": tick, "steps_us": steps});
    println!("    {json}");
}

pub fn rows() {
    println!("the median of each step of a tick, with a query plugin:");
    print("1 player who stands still", 1, |_, _, _| {});
    print("100 players who each move once a tick", 100, act);
    print("64 players who walk near each other", 64, act_near);
    print("200 players who walk near each other", 200, act_near);
}
