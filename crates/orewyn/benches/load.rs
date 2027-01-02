//! Benchmark: the tick under load. Players who each move once a tick, with
//! nobody watching, with a query plugin, and with a WebAssembly plugin that
//! reacts to or decides every move. The numbers are the median time of one
//! tick, and the part of it that is spent in the plugin. Run with
//! `cargo bench -p orewyn --features metrics --bench load` after `cargo xtask plugins`
//! ([ADR-0163](../../../docs/adr/ADR-0163-events-under-load.md)).

#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::cast_possible_truncation,
    clippy::default_trait_access,
    reason = "a benchmark prints"
)]

mod common;
#[path = "load/posts.rs"]
mod posts;
#[path = "load/stand.rs"]
mod stand;
#[path = "load/steps.rs"]
mod steps;

use std::alloc::System;
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Duration;

use common::{headless_with, joined, package_bytes, settings, step, temp, wasm};
use orewyn::model::{Acted, ClientAction, Fed, Input, Movement};
use orewyn::plugin::host::Headless;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};
use uuid::Uuid;

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

const TICKS: usize = 200;
const WARM_UP: usize = 100;

/// Blocks between two players: too far to see each other, so that a tick holds what the plugins
/// cost and not the tracking, which is quadratic in a crowd.
const APART: f64 = 1_024.0;

/// A pause between two ticks: long enough that every thread of the host sleeps.
const REST: Duration = Duration::from_millis(5);

/// One row of the report: the plugin of the client test package that is on.
struct Load {
    label: &'static str,
    plugin: Plugin,
}

enum Plugin {
    None,
    /// The package `orewyn_test_behaviors` with one query.
    Query,
    /// One plugin of `orewyn_test_clients`, by its ID.
    Client(&'static str),
}

const LOADS: [Load; 4] = [
    Load {
        label: "nobody watches moves",
        plugin: Plugin::None,
    },
    Load {
        label: "a query plugin, called each tick",
        plugin: Plugin::Query,
    },
    Load {
        label: "a plugin reacts to each move",
        plugin: Plugin::Client("test:pings"),
    },
    Load {
        label: "a plugin decides each move",
        plugin: Plugin::Client("test:moves"),
    },
];

/// The manifest of the query plugin.
const QUERY: &str = "id = \"test:bench/rows-0\"\nversion = \"1.0.0\"\n\
    [permissions]\nrequest = [\"host:log/write\", \"host:players/read\"]\n\
    [events.\"orewyn:instance/tick\"]\n[queries.players]\nread = [\"host:player/profile\"]\n";

/// The toggles that leave only the plugin `on` of a package running.
fn only(bytes: &[u8], on: &str) -> BTreeMap<String, bool> {
    orewyn::plugin::manifests_from_wasm(bytes)
        .expect("the manifests of the package")
        .iter()
        .map(|m| (m.id.to_string(), m.id.as_str() == on))
        .collect()
}

/// The package of a load, and the plugins of it that are off.
fn package(plugin: &Plugin) -> Option<(Vec<u8>, BTreeMap<String, bool>)> {
    let (bytes, on) = match plugin {
        Plugin::None => return None,
        Plugin::Query => (
            orewyn::plugin::wasm_with_manifests(&wasm("orewyn_test_behaviors"), QUERY),
            "test:bench/rows-0",
        ),
        Plugin::Client(id) => (package_bytes("orewyn_test_clients"), *id),
    };
    let toggles = only(&bytes, on);
    Some((bytes, toggles))
}

fn uuid(i: usize) -> Uuid {
    Uuid::from_u128(i as u128 + 1)
}

/// A host that records nothing, over one package of plugins, if any.
fn host_of(dir: &Path, package: Option<(Vec<u8>, BTreeMap<String, bool>)>) -> Headless {
    let mut settings = settings(dir, Path::new(""));
    if let Some((bytes, toggles)) = package {
        std::fs::write(dir.join("p.wasm"), bytes).unwrap();
        settings.toggles = toggles;
    }
    let mut host = headless_with(&settings, 1_000_000);
    host.stepper.stop_recording();
    host
}

fn join(h: &Headless, players: usize) -> Vec<Fed> {
    (0..players)
        .map(|i| h.link.feed(joined(i as u128 + 1, format!("p{i}"))))
        .collect()
}

/// Every player moves once, to a position that no plugin of [`LOADS`] cancels, and the
/// commands of the last tick leave the queues.
fn act(h: &Headless, queues: &mut [Fed], tick: usize) {
    let x = (tick % 1_000) as f64 * 0.01;
    for (i, queue) in queues.iter_mut().enumerate() {
        let to = Movement {
            position: Some([x, 64.0, i as f64 * APART]),
            rotation: None,
            on_ground: true,
            horizontal_collision: false,
        };
        let action = Acted::new(uuid(i), ClientAction::Move(to)).unwrap();
        let _ = h.link.feed(Input::Acted(action));
        if let Fed::Commands(commands) = queue {
            while commands.try_recv().is_ok() {}
        }
    }
}

/// What one tick costs, and the calls of the plugin in it.
struct Cost {
    /// The median tick.
    tick: Duration,
    /// The mean time that the tick spends in the plugin: its input, the call and the output.
    plugin: Duration,
    /// The mean number of allocations in a tick, and the mean bytes.
    allocations: f64,
    bytes: f64,
}

impl Cost {
    fn print(&self, label: &str) {
        println!(
            "  {label:<54} {:>8.1} us a tick, {:>8.2} us in the plugin, \
             {:>9.1} allocations and {:>10.0} bytes a tick",
            self.tick.as_nanos() as f64 / 1e3,
            self.plugin.as_nanos() as f64 / 1e3,
            self.allocations,
            self.bytes
        );
    }
}

fn in_plugins(h: &Headless) -> u64 {
    let all = h.stepper.stats().plugin_time();
    all.values().map(|plugin| plugin.ns).sum()
}

/// Runs the load, with `between` before each tick.
fn cost(load: &Load, players: usize, between: impl Fn(&Headless, &mut [Fed], usize)) -> Cost {
    let dir = temp("load");
    let mut h = host_of(&dir, package(&load.plugin));
    let mut queues = join(&h, players);
    let mut ticks = Vec::with_capacity(TICKS);
    let mut before = 0;
    let (mut allocations, mut bytes) = (0, 0);
    for tick in 0..WARM_UP + TICKS {
        if tick == WARM_UP {
            before = in_plugins(&h);
        }
        between(&h, &mut queues, tick);
        let region = Region::new(ALLOC);
        let took = step(&mut h);
        let made = region.change();
        if tick >= WARM_UP {
            allocations += made.allocations + made.reallocations;
            bytes += made.bytes_allocated;
            ticks.push(took);
        }
    }
    let plugin = Duration::from_nanos((in_plugins(&h) - before) / TICKS as u64);
    let _ = std::fs::remove_dir_all(dir);
    ticks.sort();
    Cost {
        tick: ticks[TICKS / 2],
        plugin,
        allocations: allocations as f64 / TICKS as f64,
        bytes: bytes as f64 / TICKS as f64,
    }
}

/// What the locator bar costs: the tick with it less the tick without it. `between` is
/// what the players do.
fn locator_bar(label: &str, players: usize, between: fn(&Headless, &mut [Fed], usize)) {
    let tick = |on: bool| {
        cost(&LOADS[0], players, |h, queues, tick| {
            if tick == 1 && !on {
                let off = Input::Console("gamerule locator_bar false".to_owned());
                let _ = h.link.feed(off);
            }
            between(h, queues, tick);
        })
        .tick
    };
    let (with, without) = (tick(true), tick(false));
    println!(
        "  {label:<54} {:>8.1} us a tick, {:>8.2} us of it the locator bar",
        with.as_nanos() as f64 / 1e3,
        with.saturating_sub(without).as_nanos() as f64 / 1e3
    );
}

fn main() {
    posts::rows();
    steps::rows();
    stand::rows();
    println!("the locator bar:");
    locator_bar("200 players who stand still", 200, |_, _, _| {});
    locator_bar("100 players who each move once a tick", 100, act);
    println!("a tick after a pause, one player who stands still:");
    for load in &LOADS[..2] {
        cost(load, 1, |_, _, _| std::thread::sleep(REST)).print(load.label);
    }
    println!("the tick under load, each player moves once a tick:");
    for load in &LOADS {
        for players in [10_usize, 100] {
            cost(load, players, act).print(&format!("{}, {players} players", load.label));
        }
    }
}
