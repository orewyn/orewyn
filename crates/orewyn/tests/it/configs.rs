//! Every configuration in `tests/configs/` starts.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests fail loudly and name the config"
)]

use std::path::{Path, PathBuf};

use orewyn::config::Config;
use orewyn::instance::Instance;

const CONFIGS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/configs");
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
    // Listed permissions must be complete, so that they also work without the blanket approval.
    if !config.plugins.approved.is_empty() {
        config.plugins.approve_all = false;
    }
    config
}

async fn starts(file: &Path) {
    let name = file.file_stem().unwrap().to_str().unwrap();
    let scratch = std::env::temp_dir().join(format!("orewyn-cfg-{}-{name}", std::process::id()));
    let config = config(file, &scratch);
    std::fs::create_dir_all(&config.plugins.dir).unwrap();
    let instance = Instance::start(&config)
        .await
        .unwrap_or_else(|e| panic!("{name}: {e:#}"));
    let report = instance.load_report();
    assert!(report.disabled.is_empty(), "{name}: {:?}", report.disabled);
    instance.shutdown().await;
    std::fs::remove_dir_all(&scratch).unwrap();
}

#[tokio::test]
async fn every_config_starts() {
    let files: Vec<PathBuf> = std::fs::read_dir(CONFIGS)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert!(!files.is_empty(), "no configs in {CONFIGS}");
    for file in files {
        starts(&file).await;
    }
}
