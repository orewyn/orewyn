//! What a started instance keeps for the packages of its plugin directory.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Duration;

use orewyn::config::{
    EventSettings, InstanceMode, PluginLimits, PluginSettings, RegionSettings, ReloadSettings,
};
use orewyn::kernel::{CommandEnv, PlayerSettings, TemplateWorlds};
use orewyn::model::{WorldInfo, WorldSet};
use orewyn::plugin::host::{Headless, Host, PipelineSettings, RegistryData};

use super::kept;

/// What the larger package holds more than the smaller one.
const PADDING: usize = 8 << 20;

fn headless(dir: &Path, cache: &Path) -> anyhow::Result<Headless> {
    let settings = PluginSettings {
        mode: InstanceMode::Standalone,
        log_levels: BTreeMap::default(),
        namespaces: BTreeMap::default(),
        threads: 0,
        approve_all: true,
        dir: dir.to_path_buf(),
        cache_dir: cache.to_path_buf(),
        toggles: BTreeMap::default(),
        approved: BTreeMap::default(),
        bands: BTreeMap::default(),
        hosts: BTreeMap::default(),
        raised: BTreeSet::default(),
    };
    let limits = PluginLimits {
        hard_deadline: Duration::from_secs(5),
        hang_deadline: Duration::from_secs(10),
        soft_deadline: Duration::from_secs(5),
        job_deadline: Duration::from_secs(10),
        memory_mib: 64,
        shared_cache_mib: 16,
        view_memory_mib: 64,
        view_distance: 16,
        traps_before_pause: 3,
        entities: 1000,
    };
    let worlds = WorldSet {
        hardcore: BTreeSet::new(),
        default: "test:w".to_owned(),
        max: 1,
        worlds: vec![WorldInfo {
            id: "test:w".to_owned(),
            spawn: (0.5, 64.0, 0.5),
            rotation: [0.0; 2],
        }],
    };
    let events = EventSettings::default();
    let pipeline = PipelineSettings {
        registry_data: RegistryData::default(),
        services: std::sync::Arc::default(),
        events: &events,
        regions: RegionSettings::default(),
        reload: ReloadSettings::default(),
        config_path: None,
        server_properties: None,
        recording: None,
        chunk_worlds: BTreeMap::default(),
        templates: TemplateWorlds::default(),
        generators: Vec::new(),
        mobs: Vec::new(),
        commands: CommandEnv::default(),
        players: PlayerSettings::default(),
        loot: None,
        paths: None,
        facts: None,
    };
    Ok(Host::headless(
        &settings,
        limits,
        &worlds,
        Vec::new(),
        pipeline,
        false,
    )?)
}

/// `value` as an unsigned LEB128 number.
fn leb(mut value: usize, out: &mut Vec<u8>) {
    while value >= 0x80 {
        out.push(value.to_le_bytes()[0] | 0x80);
        value >>= 7;
    }
    out.push(value.to_le_bytes()[0]);
}

/// `package` with a custom section of `len` bytes, which changes no code.
fn padded(mut package: Vec<u8>, len: usize) -> Vec<u8> {
    let name = b"test:padding";
    package.push(0);
    leb(1 + name.len() + len, &mut package);
    leb(name.len(), &mut package);
    package.extend_from_slice(name);
    package.resize(package.len() + len, 0x5a);
    package
}

/// The bytes that stay allocated after a start over a directory with `package`.
fn kept_by(root: &Path, name: &str, package: &[u8]) -> anyhow::Result<usize> {
    let dir = root.join(name);
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("status.wasm"), package)?;
    let cache = root.join("cache");
    // Once first, so that the measured start loads the compiled code.
    drop(headless(&dir, &cache)?);
    let (bytes, started) = kept(|| headless(&dir, &cache));
    let started = started?;
    anyhow::ensure!(
        started.report.loaded.len() == 3 && started.report.disabled.is_empty(),
        "{:?}",
        started.report
    );
    Ok(bytes)
}

/// The bytes that a start keeps for `PADDING` more bytes of packages, and `PADDING`.
pub(super) fn kept_for_more_bytes() -> anyhow::Result<(usize, usize)> {
    let built = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test/plugins/target/packages/orewyn_test_status.wasm");
    let small = std::fs::read(built)?;
    let large = padded(small.clone(), PADDING);
    let root = std::env::temp_dir().join(format!("orewyn-memory-{}", std::process::id()));
    let kept_small = kept_by(&root, "small", &small);
    let kept_large = kept_by(&root, "large", &large);
    std::fs::remove_dir_all(&root)?;
    let more = kept_large?.saturating_sub(kept_small?);
    Ok((more, PADDING))
}
