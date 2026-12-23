//! Every configuration in `examples/` starts as its README describes: with the packages that
//! the README copies, and with every plugin running.

#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "tests fail loudly and name the example"
)]

use std::path::{Path, PathBuf};

use orewyn::Instance;
use orewyn_config::Config;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../..");

fn examples() -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::fs::read_dir(Path::new(ROOT).join("examples"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    dirs
}

/// The packages that the README copies: every `orewyn_example_*.wasm` that it names.
fn packages(readme: &str) -> Vec<&str> {
    let mut found: Vec<&str> = readme
        .split(|c: char| !(c.is_ascii_alphanumeric() || "_.".contains(c)))
        .filter(|w| {
            w.starts_with("orewyn_example_") && Path::new(w).extension() == Some("wasm".as_ref())
        })
        .collect();
    found.sort_unstable();
    found.dedup();
    found
}

/// The config of `example`, moved to a free port, with everything it writes under `scratch`.
fn config(example: &Path, scratch: &Path) -> Config {
    let mut config = Config::load(&example.join("orewyn.toml")).unwrap();
    let data = example.join(&config.data_dir).canonicalize().unwrap();
    assert_eq!(
        data,
        Path::new(ROOT).join("data/vanilla").canonicalize().unwrap()
    );
    config.data_dir = data;
    config.source = None;
    config.bind.set_port(0);
    for file in [
        &mut config.ops_file,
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

async fn starts(example: &Path) {
    let name = example.file_name().unwrap().to_str().unwrap();
    let scratch = std::env::temp_dir().join(format!("orewyn-ex-{}-{name}", std::process::id()));
    let config = config(example, &scratch);
    std::fs::create_dir_all(&config.plugins.dir).unwrap();
    let readme = std::fs::read_to_string(example.join("README.md")).unwrap();
    for package in packages(&readme) {
        let built = Path::new(ROOT)
            .join("plugins/target/packages")
            .join(package);
        std::fs::copy(&built, config.plugins.dir.join(package))
            .unwrap_or_else(|e| panic!("{name}: {package} ({e}): run `cargo xtask plugins`"));
    }
    let instance = Instance::start(&config)
        .await
        .unwrap_or_else(|e| panic!("{name}: {e:#}"));
    let report = instance.load_report();
    assert!(report.disabled.is_empty(), "{name}: {:?}", report.disabled);
    for id in config.plugins.approved.keys() {
        assert!(report.loaded.contains(id), "{name}: {id} did not load");
    }
    instance.shutdown().await;
    std::fs::remove_dir_all(&scratch).unwrap();
}

#[tokio::test]
async fn every_example_starts() {
    for example in examples() {
        starts(&example).await;
    }
}

#[test]
fn the_index_lists_every_example() {
    let index = std::fs::read_to_string(Path::new(ROOT).join("examples/README.md")).unwrap();
    for example in examples() {
        let name = example.file_name().unwrap().to_str().unwrap();
        assert!(
            index.contains(&format!("]({name}/)")),
            "examples/README.md misses {name}"
        );
    }
}
