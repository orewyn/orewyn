//! Benchmark: batching. 1,000 status pings that reach the WebAssembly
//! plugins of the example in a few calls, against the same 1,000 pings one
//! at a time. The number is the time the kernel thread works for each ping.
//! Run with `cargo bench -p orewyn-host --bench events` after `cargo xtask plugins`.

#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    clippy::unchecked_time_subtraction,
    reason = "a benchmark prints"
)]

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::hint::black_box;
use std::time::Duration;

use common::ping_request;
use orewyn::config::{PluginLimits, PluginSettings};
use orewyn::plugin::host::{Host, PipelineSettings};

const PINGS: usize = 1_000;

/// The plugin settings: the example status plugins, approved.
fn settings(dir: &std::path::Path) -> PluginSettings {
    let approve = |ids: &[&str], perms: &[&str]| -> BTreeMap<String, BTreeSet<String>> {
        ids.iter()
            .map(|i| {
                (
                    (*i).to_owned(),
                    perms.iter().map(|p| (*p).to_owned()).collect(),
                )
            })
            .collect()
    };
    let mut approved = approve(&["test:status", "test:status/frames"], &[]);
    approved.extend(approve(&["test:status/sample"], &["host:players/read"]));
    PluginSettings {
        threads: 0,
        approve_all: false,
        approved,
        ..common::settings(dir, std::path::Path::new(""))
    }
}

fn main() {
    let dir = std::env::temp_dir().join(format!("orewyn-bench-ev-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let package = common::package_bytes("orewyn_test_status");
    std::fs::write(dir.join("status.wasm"), package).unwrap();
    let settings = settings(&dir);
    let limits = PluginLimits {
        soft_deadline: Duration::from_millis(5),
        hard_deadline: Duration::from_millis(20),
        hang_deadline: Duration::from_secs(10),
        memory_mib: 64,
        view_memory_mib: 64,
        view_distance: 16,
        traps_before_pause: 3,
        entities: 1024,
        shared_cache_mib: 256,
        job_deadline: Duration::from_secs(10),
    };
    let (link, events) = orewyn::model::edge_channel(4096, 8, Duration::from_secs(5));
    let host = Host::start(
        &settings,
        limits,
        &orewyn::model::WorldSet::default(),
        Vec::new(),
        events,
        Duration::from_millis(50),
        PipelineSettings {
            registry_data: orewyn::plugin::host::RegistryData::default(),
            regions: orewyn::config::RegionSettings {
                workers: 1,
                ..Default::default()
            },
            commands: orewyn::kernel::CommandEnv::default(),
            ..common::pipeline(
                orewyn::config::ReloadSettings::default(),
                &orewyn::config::EventSettings::default(),
            )
        },
    )
    .expect("host starts");
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let stats = host.stats();
    rt.block_on(async {
        for _ in 0..5 {
            black_box(link.status(ping_request("localhost", "v")).await);
        }
        let before = stats.busy();
        for _ in 0..PINGS {
            black_box(link.status(ping_request("localhost", "v")).await);
        }
        let one = (stats.busy() - before).as_nanos() as f64 / PINGS as f64;
        let before = stats.busy();
        // A task for each ping, so that all of them are in the queue before the next tick: a
        // future that nobody polls has sent nothing.
        let calls: Vec<_> = (0..PINGS)
            .map(|_| {
                let link = link.clone();
                tokio::spawn(async move { link.status(ping_request("localhost", "v")).await })
            })
            .collect();
        for c in calls {
            black_box(c.await.unwrap());
        }
        let all = (stats.busy() - before).as_nanos() as f64 / PINGS as f64;
        println!("3 WebAssembly handlers, {PINGS} pings:");
        println!("  one ping at a time: {one:>10.0} ns per ping");
        println!(
            "  all in a batch:     {all:>10.0} ns per ping ({:.1}x less)",
            one / all
        );
    });
    host.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}
