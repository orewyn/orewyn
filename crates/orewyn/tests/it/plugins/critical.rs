//! A plugin whose behaviour a world uses is never turned off.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::storage::anvil::WorldFolder;
use orewyn::wire::Nbt;

use crate::common;
use common::{logs, plugins};

/// A world in `dir` that the faulty generator makes, with its chunks saved.
fn world(dir: &Path) -> String {
    format!(
        "pregenerate-file = {:?}\n[worlds.\"orewyn:world\"]\ngenerator = \"test:faulty\"\n\
         storage = \"vanilla:anvil\"\nspawn = [0.5, 64.0, 0.5]\npath = {:?}\n",
        dir.join("pregenerate.json").display(),
        dir.join("world").display()
    )
}

async fn start(dir: &plugins::Dir, extra: &str) -> anyhow::Result<Instance> {
    let config = plugins::config(dir, extra);
    Instance::start_full(&config, Vec::new(), None, &WorldProviders::default()).await
}

/// The chunks that the save in `dir` holds, fully generated.
fn saved(dir: &Path) -> BTreeSet<(i32, i32)> {
    let mut regions = WorldFolder::new(dir.join("world"))
        .dimension("minecraft:overworld", false)
        .unwrap();
    let all = regions.chunks().unwrap();
    all.into_iter()
        .filter(|&(x, z)| {
            let chunk = regions.read_nbt(x, z).unwrap().unwrap();
            matches!(chunk.get("status"), Some(Nbt::String(s)) if s.ends_with("full"))
        })
        .collect()
}

#[tokio::test]
async fn a_generator_that_traps_still_makes_the_area_and_stays_on() {
    logs::capture();
    let area = tempfile::tempdir().unwrap();
    let dir = plugins::package_of("orewyn_test_faulty");
    let instance = start(&dir, &world(area.path())).await.unwrap();
    let from = logs::lines().len();
    // 33 by 33 chunks: over 100 traps at one for every ten.
    instance.command("pregenerate start 256 0 0");
    let done = "Finished pregenerating orewyn:world: 1089 of 1089 chunks";
    for _ in 0..3000 {
        if logs::has_line_since(from, &[done]) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert!(
        logs::has_line_since(from, &[done, "1 chunks could not be made: 3 3"]),
        "{:#?}",
        logs::lines()
    );
    let stats = instance.kernel_stats();
    assert!(stats.disabled_plugins().is_empty());
    let why = (
        "test:faulty".to_owned(),
        "generates orewyn:world".to_owned(),
    );
    assert_eq!(stats.critical_plugins(), [why]);
    let alert = ["ERROR", "orewyn::alert", "test:faulty"];
    assert!(logs::has_line(&[
        alert[0],
        alert[1],
        alert[2],
        "a chunk keeps failing"
    ]));
    assert!(logs::has_line(&[
        alert[0],
        alert[1],
        alert[2],
        "keeps trapping"
    ]));
    instance.shutdown().await;

    let all: BTreeSet<(i32, i32)> = (-16..=16)
        .flat_map(|x| (-16..=16).map(move |z| (x, z)))
        .filter(|&at| at != (3, 3))
        .collect();
    assert!(saved(area.path()).is_superset(&all));
}

#[tokio::test]
async fn a_generator_that_a_world_needs_and_that_does_not_load_stops_the_start() {
    let area = tempfile::tempdir().unwrap();
    let dir = plugins::package_of("orewyn_test_flat").withhold("test:flat", "host:blocks/read");
    let extra = world(area.path()).replace("test:faulty", "test:flat");
    let error = start(&dir, &extra)
        .await
        .err()
        .expect("the start is refused");
    let error = format!("{error:#}");
    assert!(
        error.contains("a world needs test:flat, which does not load")
            && error.contains("host:blocks/read"),
        "{error}"
    );
}

#[tokio::test]
async fn a_toggle_of_a_plugin_in_use_applies_at_the_next_start() {
    logs::capture();
    let area = tempfile::tempdir().unwrap();
    let dir = plugins::package_of("orewyn_test_faulty");
    let file = area.path().join("orewyn.toml");
    let mut extra = world(area.path());
    extra.push_str("[plugin-reload]\npoll-ms = 25\ndebounce-ms = 25\n");
    let on = plugins::config_text(&dir, &extra);
    std::fs::write(&file, &on).unwrap();
    let config = Config::load(&file).expect("test config is valid");
    let instance = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .unwrap();
    let off = plugins::config_text(&dir.toggle("test:faulty", false), &extra);
    assert_ne!(off, on);
    std::fs::write(&file, off).unwrap();
    let kept = [
        "test:faulty",
        "is in use, so this applies at the next start",
    ];
    for _ in 0..600 {
        if logs::has_line(&kept) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(logs::has_line(&kept), "{:#?}", logs::lines());
    let stats = instance.kernel_stats();
    assert!(stats.plugins().contains(&"test:faulty".to_owned()));
    instance.shutdown().await;
}

#[tokio::test]
async fn an_approval_taken_from_a_plugin_in_use_refuses_the_reload() {
    logs::capture();
    let area = tempfile::tempdir().unwrap();
    let dir = plugins::package_of("orewyn_test_flat");
    let file = area.path().join("orewyn.toml");
    let mut extra = world(area.path()).replace("test:faulty", "test:flat");
    extra.push_str("[plugin-reload]\npoll-ms = 25\ndebounce-ms = 25\n");
    let approved = plugins::config_text(&dir, &extra);
    std::fs::write(&file, &approved).unwrap();
    let config = Config::load(&file).expect("test config is valid");
    let instance = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .unwrap();
    let withheld = dir.withhold("test:flat", "host:blocks/read");
    std::fs::write(&file, plugins::config_text(&withheld, &extra)).unwrap();
    let refused = ["reload refused", "test:flat", "host:blocks/read"];
    for _ in 0..600 {
        if logs::has_line(&refused) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    assert!(logs::has_line(&refused), "{:#?}", logs::lines());
    instance.shutdown().await;
}
