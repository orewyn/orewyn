//! Benchmark: the allocations and the time of a tick with 800 cows in a pen, run by
//! `vanilla:mobs` and by `test:herd` through `orewyn:mobs/api`. The idle player is farther
//! from the pen than the view distance, so that no allocation is for what a client is sent.
//! Run with `cargo bench -p orewyn --features metrics,testclient --bench mobs` after
//! `cargo xtask plugins`.

#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    reason = "a benchmark prints"
)]

mod common;

use std::alloc::System;
use std::fmt::Write as _;
use std::time::Duration;

use common::{package_bytes, temp};
use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::plugin::manifests_from_wasm;
use orewyn::tools::testclient::TestClient;
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static GLOBAL: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

const COWS: u64 = 800;
/// The cows of a row, one block apart, in a pen of 32 blocks.
const ROW: u64 = 30;
const MEASURE: Duration = Duration::from_secs(20);

fn config(mobs: &str) -> Config {
    let dir = temp(mobs.split(':').next().unwrap());
    let mut tables = String::new();
    for package in ["orewyn_test_flat", "orewyn_test_herd"] {
        let bytes = package_bytes(package);
        for manifest in manifests_from_wasm(&bytes).unwrap() {
            let approved: Vec<_> = manifest.permissions.request.iter().collect();
            let id = manifest.id;
            writeln!(
                tables,
                "[plugins.\"{id}\"]\npermissions = {{ approved = {approved:?} }}"
            )
            .unwrap();
        }
        std::fs::write(dir.join(format!("{package}.wasm")), bytes).unwrap();
    }
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"creative\"\n\
         generator = \"test:flat\"\nphysics = \"vanilla:physics\"\nmobs = \"{mobs}\"\n\
         spawn = [0.5, 63.0, 96.5]\n\
         [plugins]\ndir = {:?}\ncache-dir = \"\"\n{tables}",
        dir.display().to_string(),
    );
    Config::from_toml(&text).unwrap()
}

/// Allocations and microseconds in `native_mobs` for one tick, over a while.
async fn a_tick(instance: &Instance) -> (f64, f64) {
    let stats = instance.kernel_stats();
    let _ = stats.steps().take();
    let (from, region) = (stats.ticks(), Region::new(GLOBAL));
    tokio::time::sleep(MEASURE).await;
    let ticks = (stats.ticks() - from) as f64;
    let allocations = region.change().allocations as f64;
    let mobs = stats.steps().take().get("native_mobs").copied();
    (allocations / ticks, mobs.unwrap_or(0) as f64 / 1e3 / ticks)
}

async fn run(mobs: &str) {
    let instance = Instance::start(&config(mobs)).await.unwrap();
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    client.login("Ann", |_, _| {}).await.unwrap();
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    tokio::spawn(async move { while client.others_for(MEASURE).await.is_ok() {} });
    tokio::time::sleep(Duration::from_secs(3)).await;
    // The ticket keeps the pen active, though no player is near.
    instance.command("forceload add -16 -16 17 17");
    tokio::time::sleep(Duration::from_secs(2)).await;
    instance.command("fill -16 63 -16 17 64 17 minecraft:stone");
    instance.command("fill -15 63 -15 16 64 16 minecraft:air");
    tokio::time::sleep(Duration::from_secs(2)).await;
    let (empty, _) = a_tick(&instance).await;
    for n in 0..COWS {
        let (x, z) = ((n % ROW) as f64 - 14.5, (n / ROW) as f64 - 13.5);
        instance.command(&format!("summon cow {x} 63 {z}"));
    }
    tokio::time::sleep(Duration::from_secs(10)).await;
    let found = instance.kernel_stats().gauges().mobs;
    assert_eq!(found, COWS, "the cows are in the world");
    let (all, mind) = a_tick(&instance).await;
    let each = (all - empty) / COWS as f64;
    println!(
        "  {mobs:<14} {empty:>8.0} allocations a tick with no cows, {all:>8.0} with {COWS}, \
         {each:>6.1} for each cow, native_mobs {mind:>7.0} us"
    );
    instance.shutdown().await;
}

#[tokio::main]
async fn main() {
    for mobs in ["vanilla:mobs", "test:herd"] {
        run(mobs).await;
    }
}
