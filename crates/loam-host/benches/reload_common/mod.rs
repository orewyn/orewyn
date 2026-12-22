//! Setup shared by the reload benchmark.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::default_trait_access,
    clippy::disallowed_methods,
    reason = "a benchmark"
)]

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use loam_config::{PluginLimits, PluginSettings};
use loam_host::{Headless, Host, PipelineSettings};
use loam_model::{WorldInfo, WorldSet};

pub const PERMS: &str = "[permissions]\nrequest = [\"host:log/write\", \"host:players/read\"]\n\
    [events.\"loam:status/ping\"]\nsets = [\"motd\"]\n";

pub fn wasm(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../plugins/target/wasm32-wasip2/release/{name}.wasm"
    ));
    std::fs::read(path).expect("run `cargo xtask plugins` first")
}

pub fn limits() -> PluginLimits {
    PluginLimits {
        soft_deadline: Duration::from_millis(500),
        hard_deadline: Duration::from_secs(5),
        memory_mib: 256,
        traps_before_disable: 3,
        max_copies: 256,
        bus_payload_bytes: 65_536,
        bus_messages_per_tick: 1024,
    }
}

pub fn settings(dir: &Path, cache: &Path) -> PluginSettings {
    PluginSettings {
        approve_all: true,
        dir: dir.to_path_buf(),
        cache_dir: cache.to_path_buf(),
        toggles: Default::default(),
        approved: Default::default(),
        scopes: Default::default(),
        worlds: Default::default(),
        bands: Default::default(),
        preset: loam_config::Preset::None,
        values: std::collections::BTreeMap::new(),
    }
}

pub fn headless(dir: &Path, cache: &Path, save_every: u64) -> Headless {
    let worlds = WorldSet {
        default: "bench:w".to_owned(),
        max: 4,
        worlds: vec![WorldInfo {
            id: "bench:w".to_owned(),
            spawn: (0.5, 64.0, 0.5),
        }],
    };
    let reload = loam_config::ReloadSettings {
        save_interval_ticks: save_every,
        state_max_bytes: 64 << 20,
        ..loam_config::ReloadSettings::default()
    };
    Host::headless(
        &settings(dir, cache),
        limits(),
        &worlds,
        Vec::new(),
        &PipelineSettings {
            max_players: 20_000,
            events: &loam_config::EventSettings::default(),
            regions: loam_config::RegionSettings::default(),
            reload,
            config_path: None,
            recording: None,
            chunk_worlds: std::collections::BTreeMap::new(),
            generators: Vec::new(),
            players: loam_kernel::PlayerSettings::default(),
            items: std::sync::Arc::default(),
        },
        false,
    )
    .expect("headless host starts")
}

pub fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("loam-bench-reload-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

pub fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1e3
}

pub fn step(h: &mut Headless) -> Duration {
    let t = Instant::now();
    h.stepper.step();
    t.elapsed()
}

pub fn loam_plugin_manifest(id: &str, extra: &str) -> String {
    format!("id = \"{id}\"\nversion = \"1.0.0\"\nkind = \"extension\"\n{PERMS}{extra}")
}
