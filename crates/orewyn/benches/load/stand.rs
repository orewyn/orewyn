//! What publishing the entities that plugins read costs: a plugin that owns entities of
//! which few move.

use orewyn::model::Input;

use super::common::{package_bytes, step, temp};
use super::{TICKS, host_of, only};

/// Ticks for the plugin to spawn all its entities and for the tick to settle.
const SPAWN_TICKS: usize = 60;

/// The median tick, and the mean time of its publishing step, in µs.
fn cost(entities: u32, movers: u32) -> (f64, f64) {
    let dir = temp("stand");
    let bytes = package_bytes("orewyn_test_horde");
    let toggles = only(&bytes, "test:horde");
    let mut host = host_of(&dir, Some((bytes, toggles)));
    let line = format!("horde stand bench:w {entities} {movers}");
    let _ = host.link.feed(Input::Console(line));
    for _ in 0..SPAWN_TICKS {
        step(&mut host);
    }
    let _ = host.stepper.stats().steps().take();
    let mut ticks: Vec<_> = (0..TICKS).map(|_| step(&mut host)).collect();
    ticks.sort();
    let publish = host.stepper.stats().steps().take()["publish"];
    let _ = std::fs::remove_dir_all(dir);
    (
        ticks[TICKS / 2].as_nanos() as f64 / 1e3,
        publish as f64 / 1e3 / TICKS as f64,
    )
}

pub fn rows() {
    println!("a plugin owns entities, and reads them by ray and by UUID:");
    for (entities, movers) in [(100, 0), (10_000, 0), (10_000, 100)] {
        let (tick, publish) = cost(entities, movers);
        let label = format!("{entities} entities, {movers} move each tick");
        println!("  {label:<54} {tick:>8.1} us a tick, {publish:>8.2} us to publish");
    }
}
