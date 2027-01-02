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
use orewyn::model::{
    ClientInfo, ConnectionInfo, Input, PlayerProfile, StatusRequest, StatusView, Text, WorldInfo,
    WorldSet,
};
use orewyn::plugin::host::{Headless, Host, NativePlugin, PipelineSettings};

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

/// Writes `component` with `manifest` as `p.wasm` of `dir`.
pub fn stage(dir: &Path, component: &str, manifest: &str) {
    stage_as(dir, component, manifest, "p.wasm");
}

pub fn stage_as(dir: &Path, component: &str, manifest: &str, file: &str) {
    std::fs::write(
        dir.join(file),
        orewyn::plugin::wasm_with_manifests(&wasm(component), manifest),
    )
    .unwrap();
}

fn connection(host: &str, protocol: i32, port: u16) -> ConnectionInfo {
    ConnectionInfo {
        protocol,
        host: host.to_owned(),
        port,
        remote_ip: std::net::Ipv4Addr::LOCALHOST.into(),
        client: ClientInfo::default(),
        operator: 0,
    }
}

/// The player with the UUID `uuid` and the name `name`, who has just joined.
pub fn joined(uuid: u128, name: String) -> Input {
    Input::Joined {
        saved: None,
        profile: PlayerProfile {
            uuid: uuid::Uuid::from_u128(uuid),
            name,
        },
        connection: connection("bench", 0, 0),
    }
}

/// A status ping of the address `host`.
pub fn ping_request(host: &str, version_name: &str) -> StatusRequest {
    StatusRequest {
        connection: connection(host, 1, 25565),
        online: 0,
        defaults: StatusView {
            motd: Text::plain("bench"),
            version_name: version_name.to_owned(),
            protocol: 1,
            online: 0,
            max: 20,
            sample: Vec::new(),
            favicon: None,
        },
    }
}

pub fn limits() -> PluginLimits {
    PluginLimits {
        soft_deadline: Duration::from_millis(500),
        hard_deadline: Duration::from_secs(5),
        hang_deadline: Duration::from_secs(10),
        memory_mib: 256,
        view_memory_mib: 64,
        view_distance: 16,
        traps_before_pause: 3,
        entities: 20_000,
        shared_cache_mib: 256,
        job_deadline: Duration::from_secs(10),
    }
}

pub fn settings(dir: &Path, cache: &Path) -> PluginSettings {
    PluginSettings {
        mode: orewyn::config::InstanceMode::Standalone,
        log_levels: BTreeMap::new(),
        namespaces: BTreeMap::new(),
        threads: 0,
        approve_all: true,
        dir: dir.to_path_buf(),
        cache_dir: cache.to_path_buf(),
        toggles: Default::default(),
        approved: Default::default(),
        bands: Default::default(),
        hosts: BTreeMap::default(),
        raised: Default::default(),
    }
}

/// A running host over the plugins in `dir`.
pub fn host(
    settings: &PluginSettings,
    worlds: &WorldSet,
    natives: Vec<Box<dyn NativePlugin>>,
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
            rotation: [0.0; 2],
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
        registry_data: orewyn::plugin::host::RegistryData::default(),
        services: std::sync::Arc::default(),
        events,
        regions: orewyn::config::RegionSettings::default(),
        reload,
        config_path: None,
        server_properties: None,
        recording: None,
        chunk_worlds: BTreeMap::new(),
        templates: orewyn::kernel::TemplateWorlds::default(),
        generators: Vec::new(),
        mobs: Vec::new(),
        commands: busy_commands(),
        players: orewyn::kernel::PlayerSettings::default(),
        loot: None,
        paths: None,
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
    format!("id = \"{id}\"\nversion = \"1.0.0\"\n{PERMS}{extra}")
}
