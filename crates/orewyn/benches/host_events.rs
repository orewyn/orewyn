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

use std::collections::{BTreeMap, BTreeSet};
use std::hint::black_box;
use std::time::Duration;

use orewyn::config::{PluginLimits, PluginSettings};
use orewyn::model::{ConnectionInfo, StatusRequest, StatusView, Text};
use orewyn::plugin::host::{Host, PipelineSettings};

const PINGS: usize = 1_000;

fn request() -> StatusRequest {
    StatusRequest {
        connection: ConnectionInfo {
            protocol: 1,
            host: "localhost".to_owned(),
            port: 25565,
            remote_ip: std::net::Ipv4Addr::LOCALHOST.into(),
            client: orewyn::model::ClientInfo::default(),
            operator: 0,
        },
        online: 0,
        defaults: StatusView {
            motd: Text::plain("bench"),
            version_name: "v".to_owned(),
            protocol: 1,
            online: 0,
            max: 20,
            sample: Vec::new(),
            favicon: None,
        },
    }
}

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
        mode: orewyn::config::InstanceMode::Standalone,
        log_levels: BTreeMap::new(),
        namespaces: BTreeMap::new(),
        approve_all: false,
        dir: dir.to_path_buf(),
        cache_dir: std::path::PathBuf::new(),
        toggles: BTreeMap::new(),
        approved,
        scopes: BTreeMap::new(),
        worlds: BTreeMap::new(),
        bands: BTreeMap::new(),
        hosts: BTreeMap::new(),
        raised: BTreeSet::default(),
        preset: orewyn::config::Preset::None,
    }
}

fn main() {
    let dir = std::env::temp_dir().join(format!("orewyn-bench-ev-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages/orewyn_test_status.wasm");
    std::fs::copy(from, dir.join("status.wasm")).expect("run `cargo xtask plugins` first");
    let settings = settings(&dir);
    let limits = PluginLimits {
        soft_deadline: Duration::from_millis(5),
        hard_deadline: Duration::from_millis(20),
        memory_mib: 64,
        traps_before_disable: 3,
        max_copies: 256,
        bus_payload_bytes: 65_536,
        bus_messages_per_tick: 1024,
        entities: 1024,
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
            services: std::sync::Arc::default(),
            events: &orewyn::config::EventSettings::default(),
            regions: orewyn::config::RegionSettings {
                workers: 1,
                ..Default::default()
            },
            reload: orewyn::config::ReloadSettings::default(),
            config_path: None,
            recording: None,
            chunk_worlds: BTreeMap::new(),
            templates: orewyn::kernel::TemplateWorlds::default(),
            generators: Vec::new(),
            commands: orewyn::kernel::CommandEnv::default(),
            players: orewyn::kernel::PlayerSettings::default(),
            loot: None,
            path_report: std::path::PathBuf::new(),
            facts: None,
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
            black_box(link.status(request()).await);
        }
        let before = stats.busy();
        for _ in 0..PINGS {
            black_box(link.status(request()).await);
        }
        let one = (stats.busy() - before).as_nanos() as f64 / PINGS as f64;
        let before = stats.busy();
        // A task for each ping, so that all of them are in the queue before the next tick: a
        // future that nobody polls has sent nothing.
        let calls: Vec<_> = (0..PINGS)
            .map(|_| {
                let link = link.clone();
                tokio::spawn(async move { link.status(request()).await })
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
