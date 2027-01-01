//! Every configuration in `tests/configs/` starts, and so does every one of an
//! earlier schema.

use crate::common::clock::count_ticks;
use std::path::{Path, PathBuf};

use orewyn::config::Config;
use orewyn::instance::Instance;

const CONFIGS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/configs");
/// Configs as written for earlier schemas, by its version. Never edit one.
const EARLIER: [(u32, &str); 3] = [
    (
        0,
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/configs-v0"),
    ),
    (
        1,
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/configs-v1"),
    ),
    (
        2,
        concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/configs-v2"),
    ),
];
const DATA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");

/// The config in `file`, moved to a free port, with everything it writes under `scratch`.
fn config(file: &Path, scratch: &Path) -> Config {
    let mut config = Config::load(file).unwrap();
    config.data_dir = PathBuf::from(DATA);
    config.source = None;
    config.bind.set_port(0);
    for file in [
        &mut config.ops_file,
        &mut config.pregenerate_file,
        &mut config.whitelist_file,
        &mut config.banned_players_file,
        &mut config.banned_ips_file,
    ] {
        *file = scratch.join(&file);
    }
    config.plugins.dir = scratch.join(&config.plugins.dir);
    config.plugins.cache_dir = PathBuf::new();
    config.events.inspector_path = scratch.join(&config.events.inspector_path);
    config.replay.path = scratch.join(&config.replay.path);
    for world in &mut config.worlds.worlds {
        if !world.path.is_empty() {
            world.path = scratch.join(&world.path).display().to_string();
        }
    }
    config
}

async fn starts(file: &Path) {
    let name = file.file_stem().unwrap().to_str().unwrap();
    let scratch = std::env::temp_dir().join(format!("orewyn-cfg-{}-{name}", std::process::id()));
    let config = config(file, &scratch);
    std::fs::create_dir_all(&config.plugins.dir).unwrap();
    let old_mobs = std::fs::read_to_string(file)
        .unwrap()
        .contains("\"vanilla:mobs\"");
    let started = Instance::start(&config).await;
    if old_mobs {
        // The core has no mobs of its own any more, so the start says what to install.
        let error = format!("{:#}", started.err().expect("the start stops"));
        assert!(error.contains("`fallow:mobs`"), "{name}: {error}");
        let _ = std::fs::remove_dir_all(&scratch);
        return;
    }
    let instance = started
        .inspect(count_ticks)
        .unwrap_or_else(|e| panic!("{name}: {e:#}"));
    let report = instance.load_report();
    assert!(report.disabled.is_empty(), "{name}: {:?}", report.disabled);
    instance.shutdown().await;
    std::fs::remove_dir_all(&scratch).unwrap();
}

fn files(dir: &str) -> Vec<PathBuf> {
    let files: Vec<PathBuf> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert!(!files.is_empty(), "no configs in {dir}");
    files
}

#[tokio::test]
async fn every_config_starts() {
    for file in files(CONFIGS) {
        assert_eq!(Config::load(&file).unwrap().upgraded_from, None, "{file:?}");
        starts(&file).await;
    }
}

#[tokio::test]
async fn every_config_of_an_earlier_schema_starts() {
    for (version, dir) in EARLIER {
        for file in files(dir) {
            assert_eq!(Config::load(&file).unwrap().upgraded_from, Some(version));
            starts(&file).await;
        }
    }
}

#[test]
fn a_config_of_a_newer_schema_stops_the_binary() {
    let temp = tempfile::tempdir().unwrap();
    let file = temp.path().join("orewyn.toml");
    std::fs::write(&file, "config-version = 1000").unwrap();
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_orewyn"))
        .arg("--config")
        .arg(&file)
        .output()
        .unwrap();
    let said = [out.stdout, out.stderr].concat();
    let said = String::from_utf8_lossy(&said);
    assert!(!out.status.success(), "{said}");
    assert!(said.contains("the newest is 3"), "{said}");
}
