//! Setup shared by the host benchmarks.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::default_trait_access,
    clippy::disallowed_methods,
    dead_code,
    reason = "a benchmark; each one uses some helpers"
)]

use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use orewyn::config::{PluginLimits, PluginSettings};
use orewyn::model::{WorldInfo, WorldSet};
use orewyn::plugin::host::{Headless, Host, NativeFoundation, PipelineSettings};

pub const PERMS: &str = "[permissions]\nrequest = [\"host:log/write\", \"host:players/read\"]\n\
    [events.\"orewyn:status/ping\"]\nsets = [\"motd\"]\n";

pub fn wasm(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!(
        "../../test/plugins/target/wasm32-wasip2/release/{name}.wasm"
    ));
    std::fs::read(path).expect("run `cargo xtask plugins` first")
}

/// A test plugin as `cargo xtask plugins` packs it, with its own manifests.
pub fn package_bytes(name: &str) -> Vec<u8> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join(format!("../../test/plugins/target/packages/{name}.wasm"));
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
        entities: 1024,
        job_deadline: Duration::from_secs(10),
    }
}

pub fn settings(dir: &Path, cache: &Path) -> PluginSettings {
    PluginSettings {
        mode: orewyn::config::InstanceMode::Standalone,
        log_levels: BTreeMap::new(),
        namespaces: BTreeMap::new(),
        approve_all: true,
        dir: dir.to_path_buf(),
        cache_dir: cache.to_path_buf(),
        toggles: Default::default(),
        approved: Default::default(),
        scopes: Default::default(),
        worlds: Default::default(),
        bands: Default::default(),
        hosts: BTreeMap::default(),
        raised: Default::default(),
        preset: orewyn::config::Preset::None,
    }
}

/// A running host over the plugins in `dir`.
pub fn host(
    settings: &PluginSettings,
    worlds: &WorldSet,
    natives: Vec<Box<dyn NativeFoundation>>,
) -> Host {
    let (_link, events) = orewyn::model::edge_channel(8, 8, Duration::from_millis(100));
    Host::start(
        settings,
        limits(),
        worlds,
        natives,
        events,
        Duration::from_millis(50),
        pipeline(
            orewyn::config::ReloadSettings::default(),
            &Default::default(),
        ),
    )
    .expect("host starts")
}

pub fn one_world() -> WorldSet {
    WorldSet {
        hardcore: BTreeSet::new(),
        default: "bench:w".to_owned(),
        max: 4,
        worlds: vec![WorldInfo {
            id: "bench:w".to_owned(),
            spawn: (0.5, 64.0, 0.5),
        }],
    }
}

/// Room for the players of the benchmark.
fn busy_commands() -> orewyn::kernel::CommandEnv {
    let commands = orewyn::kernel::CommandEnv::default();
    let max = orewyn::model::Setting::MaxPlayers(20_000);
    commands.access.live().set(max);
    commands
}

pub fn pipeline(
    reload: orewyn::config::ReloadSettings,
    events: &orewyn::config::EventSettings,
) -> PipelineSettings<'_> {
    PipelineSettings {
        services: std::sync::Arc::default(),
        events,
        regions: orewyn::config::RegionSettings::default(),
        reload,
        config_path: None,
        recording: None,
        chunk_worlds: BTreeMap::new(),
        templates: orewyn::kernel::TemplateWorlds::default(),
        generators: Vec::new(),
        commands: busy_commands(),
        players: orewyn::kernel::PlayerSettings::default(),
        loot: None,
        path_report: PathBuf::new(),
        facts: None,
    }
}

pub fn headless(dir: &Path, cache: &Path, save_every: u64) -> Headless {
    headless_with(&settings(dir, cache), save_every)
}

pub fn headless_with(settings: &PluginSettings, save_every: u64) -> Headless {
    let reload = orewyn::config::ReloadSettings {
        save_interval_ticks: save_every,
        state_max_bytes: 64 << 20,
        ..orewyn::config::ReloadSettings::default()
    };
    Host::headless(
        settings,
        limits(),
        &one_world(),
        Vec::new(),
        pipeline(reload, &Default::default()),
        false,
    )
    .expect("headless host starts")
}

pub fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("orewyn-bench-host-{}-{name}", std::process::id()));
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

pub fn orewyn_plugin_manifest(id: &str, extra: &str) -> String {
    format!("id = \"{id}\"\nversion = \"1.0.0\"\nkind = \"extension\"\n{PERMS}{extra}")
}
