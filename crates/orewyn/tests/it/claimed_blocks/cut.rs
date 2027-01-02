//! Many starts in one tick are cut into several calls, with the same result
//! ([ADR-2934](../../../../../docs/adr/ADR-2934-a-long-batch-is-cut-by-count.md)): observer
//! clocks of `test:crops` all pulse, and a plugin that only notes its calls sees each start
//! once, in calls of one tick.

mod notes;

use crate::common::clock;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use notes::{Calls, Notes};
use orewyn::instance::Instance;
use orewyn::plugin::host::NativePlugin;
use orewyn::tools::testclient::TestClient;

use crate::common::building::{joined, providers, state_of, world};
use crate::common::logs;
use crate::common::plugins::{Dir, config, stage};
use crate::common::scene;
use crate::common::worlds::seen;

fn still() -> String {
    format!(
        "{}[tick]\nrandom-tick-speed = 0\n",
        world("creative", 0.5, None)
    )
}

pub(super) async fn start(
    dir: &Dir,
    natives: Vec<Box<dyn NativePlugin>>,
) -> (Instance, TestClient) {
    logs::capture();
    let config = config(dir, &still());
    let instance = Instance::start_full(&config, natives, None, &providers("stone"))
        .await
        .expect("instance starts");
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

#[tokio::test]
async fn a_long_batch_is_cut_into_calls_of_one_tick() {
    let calls = Calls::default();
    let dir = scene::add(stage(&[]).approve("test:notes", &["host:blocks/behaviour"]));
    let (instance, mut ann) = start(&dir, vec![Box::new(Notes(Arc::clone(&calls)))]).await;
    scene::fill(&instance, [-15, 70, -10], [14, 70, 9], "sponge");
    for _ in 0..600 {
        let total: usize = calls.lock().unwrap().iter().map(|c| c.1.len() / 2).sum();
        if total >= 600 {
            break;
        }
        seen(&mut ann, 100).await;
    }
    let calls = calls.lock().unwrap().clone();
    // A placing is two words: the position and the state before.
    let sizes: Vec<usize> = calls.iter().map(|c| c.1.len() / 2).collect();
    assert_eq!(sizes, [256, 256, 88], "{:#?}", logs::lines());
    assert!(calls.iter().all(|c| c.0 == calls[0].0), "one tick");
    let starts: BTreeSet<u64> = calls
        .iter()
        .flat_map(|c| c.1.iter().copied().step_by(2))
        .collect();
    assert_eq!(starts.len(), 600);
    instance.shutdown().await;
}

/// Where the clocks stand: rows of observers that face each other in pairs, every second
/// block, so that no clock sees another.
fn clocks(count: i32) -> Vec<[[i32; 3]; 2]> {
    (0..count)
        .map(|n| {
            let (x, z) = (n % 22 * 2 - 22, n / 22 * 3 - 24);
            [[x, 70, z], [x, 70, z + 1]]
        })
        .collect()
}

/// `test:crops` with the observers claimed, or with nothing claimed.
pub(super) fn crops(claimed: bool) -> Dir {
    let blocks = if claimed {
        "[blocks]\n\"minecraft:observer\" = [\"scheduled-tick\", \"shape\"]\n"
    } else {
        ""
    };
    let manifest = format!(
        "id = \"test:crops\"\nversion = \"1.0.0\"\n\
         [permissions]\nrequest = [\"host:blocks/behaviour\", \"host:blocks/read\", \"host:blocks/write\", \"host:log/write\", \"host:players/state\", \"host:display/write\", \"host:progress/write\"]\n\
         [events.\"orewyn:block/grow\"]\nsets = [\"cancel\"]\n{blocks}"
    );
    scene::add(stage(&[("orewyn_test_crops", &[manifest])]))
}

/// Builds the clocks while the ticks are frozen, so that all of them start in one tick.
fn build(instance: &Instance, clocks: &[[[i32; 3]; 2]]) {
    scene::freeze(instance, true);
    for &[at, facing] in clocks {
        let pair = [
            (at, "observer[facing=south]"),
            (facing, "observer[facing=north]"),
        ];
        scene::blocks(instance, pair);
    }
    scene::freeze(instance, false);
}

#[tokio::test]
async fn many_clocks_of_a_plugin_pulse_across_several_calls() {
    let dir = crops(true);
    let (instance, mut ann) = start(&dir, Vec::new()).await;
    let clocks = clocks(300);
    build(&instance, &clocks);
    let all: Vec<[i32; 3]> = clocks.concat();
    let lit: BTreeSet<Option<u32>> = ["south", "north"]
        .map(|f| state_of(&format!("observer[facing={f},powered=true]")))
        .into();
    let mut powered = BTreeSet::new();
    let mut unpowered = BTreeSet::new();
    for _ in 0..3000 {
        seen(&mut ann, 20).await;
        for &[x, y, z] in &all {
            if lit.contains(&ann.block_at(x, y, z)) {
                powered.insert([x, y, z]);
            } else if powered.contains(&[x, y, z]) {
                unpowered.insert([x, y, z]);
            }
        }
        if unpowered.len() == all.len() {
            break;
        }
    }
    let quiet: Vec<_> = all.iter().filter(|p| !unpowered.contains(*p)).collect();
    assert!(quiet.is_empty(), "{quiet:?} {:#?}", logs::lines());
    instance.shutdown().await;
}

/// The cost of 100 clocks in a plugin and in the core, for `docs/design/performance.md`:
/// `cargo test --release -p orewyn --all-features --test it clock_cost -- --ignored --nocapture`
#[tokio::test]
#[ignore = "a measurement, run by hand"]
#[allow(clippy::print_stdout, reason = "a measurement")]
async fn clock_cost() {
    for claimed in [false, true] {
        let dir = crops(claimed);
        let (instance, mut ann) = start(&dir, Vec::new()).await;
        build(&instance, &clocks(100));
        seen(&mut ann, 3000).await;
        let stats = instance.kernel_stats();
        let _ = stats.take_tick_ns();
        let mut ticks = Vec::new();
        while ticks.len() < 1000 {
            clock::sleep(Duration::from_millis(100)).await;
            seen(&mut ann, 10).await;
            ticks.extend(stats.take_tick_ns());
        }
        ticks.sort_unstable();
        let mean = ticks.iter().sum::<u64>() / ticks.len() as u64;
        println!(
            "claimed {claimed}: mean {mean} ns, median {} ns of {} ticks",
            ticks[ticks.len() / 2],
            ticks.len()
        );
        instance.shutdown().await;
    }
}
