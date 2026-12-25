//! Benchmark of event dispatch: one player moves each tick and one plugin
//! decides and reacts to the move, while 1, 64 and 1,024 region copies of
//! plugins that do not subscribe are loaded. The cost of the event must not
//! grow with those copies. Run with
//! `cargo bench -p orewyn --bench bystanders`.

#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::panic,
    clippy::print_stdout,
    dead_code,
    reason = "a benchmark prints"
)]

#[path = "../tests/it/kernel/common/mod.rs"]
mod common;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use common::{Native, join_rx, manifest, parts_full, plugin};
use orewyn::kernel::replay::Stepper;
use orewyn::kernel::{
    CopyFactory, EventSettings, PluginInstance, ScopeContext, TickOutput, WorldPlugin,
};
use orewyn::model::{Acted, ClientAction, Input, Movement, WorldInfo, WorldSet};
use orewyn::plugin::WorldSelect;

const TICKS: usize = 4_000;
const WARM_UP: usize = 200;
/// The counts of copies that do not subscribe.
const COPIES: [usize; 3] = [1, 64, 1_024];

struct Idle;

impl CopyFactory for Idle {
    fn start(&self, _: &ScopeContext) -> Result<Box<dyn PluginInstance>, String> {
        Ok(Box::new(Native {
            handler: Box::new(|_| Ok(TickOutput::default())),
            traps: Arc::default(),
        }))
    }
}

fn bystanders(n: usize) -> Vec<WorldPlugin> {
    (0..n)
        .map(|i| {
            let m = manifest(&format!("t:idle-{i}"), "[scaling]\nsafe = [\"region\"]\n");
            WorldPlugin::new(m, WorldSelect::All, Box::new(Idle)).at_region()
        })
        .collect()
}

fn one_world() -> WorldSet {
    WorldSet {
        default: "t:w".to_owned(),
        max: 1,
        worlds: vec![WorldInfo {
            id: "t:w".to_owned(),
            spawn: (0.5, 64.0, 0.5),
        }],
        ..WorldSet::default()
    }
}

/// The median time of a tick with `copies` region copies that do not subscribe.
fn median_tick(copies: usize) -> Duration {
    let calls: Arc<AtomicU64> = Arc::default();
    let seen = Arc::clone(&calls);
    let m = manifest(
        "t:watch",
        "[events.\"orewyn:player/move\"]\nsets = [\"cancel\"]\nreact = true\n",
    );
    let (watcher, _) = plugin(m, move |input| {
        let n = input.decide.len() + input.react.len();
        seen.fetch_add(n as u64, Ordering::Relaxed);
        Ok(TickOutput::default())
    });
    let (mut parts, link) = parts_full(
        vec![watcher],
        bystanders(copies),
        one_world(),
        3,
        EventSettings::default(),
    );
    parts.config.max_copies = copies;
    let mut stepper = Stepper::new(parts, false);
    stepper.stop_recording();
    let (uuid, mut rx) = join_rx(&link, "Ann");
    let mut times = Vec::with_capacity(TICKS);
    for tick in 0..WARM_UP + TICKS {
        let x = f64::from(u32::try_from(tick % 100).unwrap()) * 0.01;
        let to = Movement {
            position: Some([x, 64.0, 0.5]),
            rotation: None,
            on_ground: true,
            horizontal_collision: false,
        };
        let _ = link.feed(Input::Acted(
            Acted::new(uuid, ClientAction::Move(to)).unwrap(),
        ));
        let started = Instant::now();
        stepper.step();
        if tick >= WARM_UP {
            times.push(started.elapsed());
        }
        while rx.try_recv().is_ok() {}
    }
    assert!(
        calls.load(Ordering::Relaxed) >= 2 * TICKS as u64,
        "the subscriber decides and reacts each tick"
    );
    times.sort();
    times[TICKS / 2]
}

fn main() {
    println!("one move each tick, one subscriber, region copies that do not subscribe:");
    for copies in COPIES {
        let tick = median_tick(copies);
        println!(
            "  {copies:>5} copies: {:>8.2} us a tick",
            tick.as_secs_f64() * 1e6
        );
    }
}
