//! A plugin whose behaviour a world uses is never turned off.

use crate::common::clock;
use crate::common::clock::count_ticks;
use std::collections::BTreeSet;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::storage::anvil::WorldFolder;
use orewyn::wire::Nbt;

use crate::common;
use common::worlds::join;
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
    Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .inspect(count_ticks)
}

/// The chunks that the save in `dir` holds, fully generated.
pub(crate) fn saved(dir: &Path) -> BTreeSet<(i32, i32)> {
    let regions = WorldFolder::new(dir.join("world"))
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

/// The chunks from -16 to 16 but the bad one.
const AREA: usize = 33 * 33 - 1;

#[tokio::test]
async fn a_generator_that_traps_still_makes_the_area_and_stays_on() {
    logs::capture();
    let area = tempfile::tempdir().unwrap();
    let dir = plugins::package_of("orewyn_test_faulty");
    // Over 100 traps at one for every ten chunks. A player keeps the chunks wanted, so each
    // one that traps is tried until it is made.
    let view = "[worlds]\nview-distance = 16\n[worlds.\"orewyn:world\"]";
    let extra = world(area.path()).replace("[worlds.\"orewyn:world\"]", view);
    let instance = start(&dir, &extra).await.unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    let all = ann.wait_for_chunks(AREA, Duration::from_mins(5)).await;
    assert!(all.unwrap(), "{:#?}", logs::lines());
    let stats = instance.kernel_stats();
    assert!(stats.paused_plugins().is_empty());
    let why = (
        "test:faulty".to_owned(),
        "generates orewyn:world".to_owned(),
    );
    assert_eq!(stats.critical_plugins(), [why]);
    let alerted = |what| logs::has_line(&["ERROR", "orewyn::alert", "test:faulty", what]);
    assert!(alerted("keeps trapping"));
    for _ in 0..600 {
        if alerted("a chunk keeps failing") {
            break;
        }
        clock::sleep(Duration::from_millis(100)).await;
    }
    assert!(alerted("a chunk keeps failing"), "{:#?}", logs::lines());
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pregeneration_goes_past_a_chunk_that_keeps_failing_and_names_it() {
    logs::capture();
    let area = tempfile::tempdir().unwrap();
    let dir = plugins::package_of("orewyn_test_faulty");
    let instance = start(&dir, &world(area.path())).await.unwrap();
    let from = logs::lines().len();
    instance.command("pregenerate start 64 0 0");
    let done = "Finished pregenerating orewyn:world: 81 of 81 chunks";
    for _ in 0..3000 {
        if logs::has_line_since(from, &[done]) {
            break;
        }
        clock::sleep(Duration::from_millis(100)).await;
    }
    // A chunk may be unlucky three times in a row and be named beside the bad one.
    let named = logs::lines()
        .iter()
        .any(|l| l.contains(done) && l.contains("could not be made:") && l.contains("3 3"));
    assert!(named, "{:#?}", logs::lines());
    instance.shutdown().await;
    assert!(!saved(area.path()).contains(&(3, 3)));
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
    let config = plugins::load(&file);
    let instance = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .inspect(count_ticks)
        .unwrap();
    let off = plugins::config_text(&dir.toggle("test:faulty", false), &extra);
    assert_ne!(off, on);
    std::fs::write(&file, off).unwrap();
    let kept = ["test:faulty", "which changes only with a restart"];
    for _ in 0..600 {
        if logs::has_line(&kept) {
            break;
        }
        clock::sleep(Duration::from_millis(50)).await;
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
    let config = plugins::load(&file);
    let instance = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .inspect(count_ticks)
        .unwrap();
    let withheld = dir.withhold("test:flat", "host:blocks/read");
    std::fs::write(&file, plugins::config_text(&withheld, &extra)).unwrap();
    let refused = ["reload refused", "test:flat", "host:blocks/read"];
    for _ in 0..600 {
        if logs::has_line(&refused) {
            break;
        }
        clock::sleep(Duration::from_millis(50)).await;
    }
    assert!(logs::has_line(&refused), "{:#?}", logs::lines());
    instance.shutdown().await;
}

#[tokio::test]
async fn a_toggle_does_not_hide_an_approval_taken_from_a_plugin_in_use() {
    logs::capture();
    let area = tempfile::tempdir().unwrap();
    let dir = plugins::package_of("orewyn_test_flat");
    let file = area.path().join("orewyn.toml");
    let mut extra = world(area.path()).replace("test:faulty", "test:flat");
    extra.push_str("[plugin-reload]\npoll-ms = 25\ndebounce-ms = 25\n");
    std::fs::write(&file, plugins::config_text(&dir, &extra)).unwrap();
    let config = plugins::load(&file);
    let instance = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .inspect(count_ticks)
        .unwrap();
    // A plugin in use stays on when it is turned off, so its approvals still count.
    let changed = dir
        .toggle("test:flat", false)
        .withhold("test:flat", "host:blocks/read");
    std::fs::write(&file, plugins::config_text(&changed, &extra)).unwrap();
    let refused = ["reload refused", "test:flat", "host:blocks/read"];
    for _ in 0..600 {
        if logs::has_line(&refused) {
            break;
        }
        clock::sleep(Duration::from_millis(50)).await;
    }
    assert!(logs::has_line(&refused), "{:#?}", logs::lines());
    instance.shutdown().await;
}

#[tokio::test]
async fn new_limits_for_a_removed_package_in_use_wait_for_the_next_start() {
    logs::capture();
    let area = tempfile::tempdir().unwrap();
    let mut dir = plugins::package_of("orewyn_test_faulty");
    let file = area.path().join("orewyn.toml");
    let mut extra = world(area.path());
    extra.push_str("[plugin-reload]\npoll-ms = 25\ndebounce-ms = 25\n");
    std::fs::write(&file, plugins::config_text(&dir, &extra)).unwrap();
    let config = plugins::load(&file);
    let instance = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .inspect(count_ticks)
        .unwrap();
    let from = logs::lines().len();
    // Its bytes are gone, so no new copy of it can start.
    std::fs::remove_file(dir.path.join("orewyn_test_faulty.wasm")).unwrap();
    let raise = "raise-limits = true\n".to_owned();
    dir.extra.push(("test:faulty".to_owned(), raise));
    std::fs::write(&file, plugins::config_text(&dir, &extra)).unwrap();
    let kept = ["the package of test:faulty is gone"];
    for _ in 0..600 {
        if logs::has_line_since(from, &kept) {
            break;
        }
        clock::sleep(Duration::from_millis(50)).await;
    }
    assert!(logs::has_line_since(from, &kept), "{:#?}", logs::lines());
    // Time for the two files to settle into one set and for that set to end.
    clock::sleep(Duration::from_secs(1)).await;
    assert!(
        !logs::has_line_since(from, &["reload refused"]),
        "{:#?}",
        logs::lines()
    );
    instance.shutdown().await;
}
