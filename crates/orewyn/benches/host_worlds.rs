//! Benchmark: what a world-scope plugin costs. Starts the host with one
//! world-scope plugin in 1, 10 and 64 worlds and reports the start time and
//! the resident memory for each copy. Run with `cargo bench -p orewyn-host
//! --bench worlds` after `cargo xtask plugins`.

#![allow(
    clippy::disallowed_methods,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stdout,
    clippy::cast_precision_loss,
    reason = "a benchmark prints"
)]

use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

use orewyn::config::{PluginLimits, PluginSettings};
use orewyn::model::{WorldInfo, WorldSet};
use orewyn::plugin::host::Host;

const ID: &str = "test:world-counter";

fn rss_kib() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    status
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))
        .and_then(|v| v.split_whitespace().next()?.parse().ok())
        .unwrap_or(0)
}

fn limits() -> PluginLimits {
    PluginLimits {
        soft_deadline: Duration::from_millis(5),
        hard_deadline: Duration::from_millis(20),
        memory_mib: 64,
        traps_before_disable: 3,
        max_copies: 256,
        bus_payload_bytes: 65_536,
        bus_messages_per_tick: 1024,
        entities: 1024,
        job_deadline: Duration::from_secs(10),
    }
}

fn worlds(n: usize) -> WorldSet {
    let worlds = (0..n)
        .map(|i| WorldInfo {
            id: format!("bench:w{i:03}"),
            spawn: (0.5, 64.0, 0.5),
        })
        .collect();
    WorldSet {
        hardcore: BTreeSet::new(),
        default: "bench:w000".to_owned(),
        max: 256,
        worlds,
    }
}

fn run(dir: &std::path::Path, n: usize) {
    let perms = [
        "host:log/write",
        "host:players/read",
        "host:worlds/read",
        "host:worlds/manage",
        "host:players/message",
        "host:bus/send",
    ];
    let settings = PluginSettings {
        mode: orewyn::config::InstanceMode::Standalone,
        log_levels: BTreeMap::new(),
        namespaces: BTreeMap::new(),
        approve_all: false,
        dir: dir.to_path_buf(),
        cache_dir: std::path::PathBuf::new(),
        toggles: BTreeMap::new(),
        approved: BTreeMap::from([(
            ID.to_owned(),
            perms
                .iter()
                .map(|p| (*p).to_owned())
                .collect::<BTreeSet<_>>(),
        )]),
        scopes: BTreeMap::from([(ID.to_owned(), "world".to_owned())]),
        worlds: BTreeMap::from([(ID.to_owned(), vec!["bench:*".to_owned()])]),
        bands: BTreeMap::new(),
        hosts: BTreeMap::default(),
        raised: BTreeSet::default(),
        preset: orewyn::config::Preset::None,
    };
    let (_link, events) = orewyn::model::edge_channel(8, 8, Duration::from_millis(100));
    let before = rss_kib();
    let started = Instant::now();
    let host = Host::start(
        &settings,
        limits(),
        &worlds(n),
        Vec::new(),
        events,
        Duration::from_millis(50),
        orewyn::plugin::host::PipelineSettings {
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
    let took = started.elapsed();
    let grown = rss_kib().saturating_sub(before);
    println!(
        "{n:>3} worlds: start {:.1} ms ({:.2} ms per copy), {} KiB per copy",
        took.as_secs_f64() * 1e3,
        took.as_secs_f64() * 1e3 / n as f64,
        grown / n as u64
    );
    host.shutdown();
}

fn main() {
    let dir = std::env::temp_dir().join(format!("orewyn-bench-w-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let wasm = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/wasm32-wasip2/release/orewyn_test_worlds.wasm");
    let bytes = std::fs::read(&wasm).expect("run `cargo xtask plugins` first");
    let manifest = format!(
        "id = \"{ID}\"\nversion = \"1.0.0\"\nkind = \"extension\"\n\
         [scaling]\nsafe = [\"instance\", \"world\"]\n\
         [permissions]\nrequest = [\"host:log/write\", \"host:players/read\", \"host:worlds/read\", \
         \"host:worlds/manage\", \"host:players/message\", \"host:bus/send\"]\n\
         [events.\"orewyn:world/player-entered\"]\n[events.\"orewyn:world/player-left\"]\n"
    );
    std::fs::write(
        dir.join("p.wasm"),
        orewyn::plugin::wasm_with_manifests(&bytes, &manifest),
    )
    .unwrap();
    for n in [1, 10, 64] {
        run(&dir, n);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
