//! Benchmark: what a hot reload costs. Reports the pause of the tick that
//! applies a reload against the size of the plugin's state, the pause of a
//! component migration against the number of rows, the start time of ten
//! plugins with a cold and a warm compilation cache, and what a periodic
//! save adds to a tick. Run with `cargo bench -p orewyn-host --bench reload`
//! after `cargo xtask plugins`.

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

use common::{
    headless, joined, ms, orewyn_plugin_manifest, package_bytes, stage, stage_as, step, temp, wasm,
};

use std::path::Path;
use std::time::{Duration, Instant};

use orewyn::kernel::replay::{ReloadFile, ReloadRecord};
use orewyn::plugin::host::Headless;

/// Reloads `p.wasm` with `component` and times the tick that applies it against `plain`.
fn reload_pause(h: &mut Headless, component: &str, manifest: &str, plain: Duration) -> String {
    let record = ReloadRecord {
        files: vec![ReloadFile {
            name: "p.wasm".to_owned(),
            bytes: Some(orewyn::plugin::wasm_with_manifests(
                &wasm(component),
                manifest,
            )),
        }],
        config: None,
    };
    h.reload(&record).expect("the reload is built");
    let paused = step(h);
    format!(
        "tick {:.2} ms, plain tick {:.2} ms, pause {:.2} ms",
        ms(paused),
        ms(plain),
        ms(paused.saturating_sub(plain))
    )
}

fn pause_by_state() {
    println!("reload pause against the size of the state:");
    for bytes in [1_usize << 10, 1 << 20, 15 << 20] {
        let dir = temp("state");
        let id = format!("test:bench/ballast-{bytes}");
        let manifest = orewyn_plugin_manifest(&id, "");
        stage(&dir, "orewyn_test_reload_counter_v1", &manifest);
        let mut h = headless(&dir, Path::new(""), 1_000_000);
        let plain = (0..5).map(|_| step(&mut h)).min().unwrap();
        let pause = reload_pause(&mut h, "orewyn_test_reload_counter_v2", &manifest, plain);
        println!("  {bytes:>9} bytes of state: {pause}");
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn join(h: &mut Headless, n: usize) {
    for i in 0..n {
        let _ = h.link.feed(joined(i as u128 + 1, format!("p{i}")));
    }
}

fn pause_by_rows() {
    println!("component migration pause against the number of rows:");
    for rows in [1_usize, 100, 10_000] {
        let dir = temp("rows");
        let v1 = format!(
            "{}[components.\"test:score\"]\nsize = 4\n\
             [events.\"orewyn:instance/tick\"]\n[queries.players]\nread = [\"host:player/profile\"]\nwrite = [\"test:score\"]\n",
            orewyn_plugin_manifest("test:scores", "")
        );
        let v2 = format!(
            "{}[components.\"test:score\"]\nsize = 8\nversion = 2\nmigrates-from = [1]\n\
             [events.\"orewyn:instance/tick\"]\n[queries.scored]\nread = [\"test:score\"]\nread-versions = {{ \"test:score\" = 2 }}\n",
            orewyn_plugin_manifest("test:scores", "")
        );
        stage(&dir, "orewyn_test_reload_components_v1", &v1);
        let mut h = headless(&dir, Path::new(""), 1_000_000);
        join(&mut h, rows);
        for _ in 0..4 {
            step(&mut h);
        }
        let plain = (0..3).map(|_| step(&mut h)).min().unwrap();
        let pause = reload_pause(&mut h, "orewyn_test_reload_components_v2", &v2, plain);
        println!("  {rows:>6} rows: {pause}");
        let _ = std::fs::remove_dir_all(dir);
    }
}

fn start_time() {
    println!("start of 10 plugins, cold and warm compilation cache:");
    let dir = temp("start");
    let cache = temp("cache");
    let bytes = wasm("orewyn_test_reload_plain_v1");
    for i in 0..10 {
        let m = format!(
            "id = \"test:bench/p{i}\"\nversion = \"1.0.0\"\n\
             [permissions]\nrequest = [\"host:log/write\"]\n"
        );
        std::fs::write(
            dir.join(format!("p{i}.wasm")),
            orewyn::plugin::wasm_with_manifests(&bytes, &m),
        )
        .unwrap();
    }
    for label in ["cold", "warm"] {
        let t = Instant::now();
        let h = headless(&dir, &cache, 100);
        println!("  {label}: {:.0} ms", ms(t.elapsed()));
        drop(h);
        // The cache writes in the background; give it a moment to settle.
        std::thread::sleep(Duration::from_millis(500));
    }
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(cache);
}

/// Eight packages that are not the same code, where [`start_time`] has one ten times.
fn cold_start_of_different_packages() {
    let dir = temp("different");
    let cache = temp("different-cache");
    for name in [
        "entities",
        "command_values",
        "data",
        "crops",
        "data_packs",
        "pistons",
        "templates",
        "movers",
    ] {
        let file = format!("orewyn_test_{name}");
        std::fs::write(dir.join(format!("{file}.wasm")), package_bytes(&file)).unwrap();
    }
    let t = Instant::now();
    let h = headless(&dir, &cache, 100);
    println!(
        "start of 8 different packages, cold compilation cache: {:.0} ms",
        ms(t.elapsed())
    );
    drop(h);
    let _ = std::fs::remove_dir_all(dir);
    let _ = std::fs::remove_dir_all(cache);
}

/// The median tick that posts a save, and the median of the others, with `plugins` plugins
/// of `bytes` of state each, out of step as on a live instance.
fn save_ticks(plugins: u64, bytes: usize) -> (f64, f64) {
    const EVERY: u64 = 20;
    let dir = temp("save");
    for i in 0..plugins {
        // No events, so that ten of them do not conflict over the MOTD.
        let m = format!(
            "id = \"test:bench{i}/ballast-{bytes}\"\nversion = \"1.0.0\"\n\
             [permissions]\nrequest = [\"host:log/write\"]\n"
        );
        stage_as(
            &dir,
            "orewyn_test_reload_counter_v1",
            &m,
            &format!("p{i}.wasm"),
        );
    }
    let mut h = headless(&dir, Path::new(""), EVERY);
    h.stepper.out_of_step(Duration::from_millis(20));
    let (mut saves, mut others) = (Vec::new(), Vec::new());
    let turns: Vec<u64> = (0..plugins).map(|i| i * EVERY / plugins).collect();
    for tick in 1..=EVERY * 20 {
        let took = ms(step(&mut h));
        let posts = turns.contains(&(tick % EVERY));
        if posts { &mut saves } else { &mut others }.push(took);
        // The pace of a live instance, so that a save has ended before the next one.
        std::thread::sleep(Duration::from_millis(5));
    }
    let _ = std::fs::remove_dir_all(dir);
    (median(saves), median(others))
}

fn median(mut of: Vec<f64>) -> f64 {
    of.sort_by(f64::total_cmp);
    of.get(of.len() / 2).copied().unwrap_or_default()
}

fn periodic_save() {
    println!("what a tick that posts a periodic save takes, against another tick:");
    for (plugins, bytes) in [
        (1, 1_usize << 10),
        (1, 1 << 20),
        (1, 15 << 20),
        (10, 15 << 20),
    ] {
        let (save, other) = save_ticks(plugins, bytes);
        println!(
            "  {plugins:>2} plugins of {bytes:>9} bytes: {save:.3} ms, other tick {other:.3} ms"
        );
    }
}

fn main() {
    pause_by_state();
    pause_by_rows();
    start_time();
    cold_start_of_different_packages();
    periodic_save();
}
