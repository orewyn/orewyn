//! The game rule `spawn_phantoms`, as a client sees it.

use crate::common::clock;
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use common::building::{joined, providers, world};
use common::plugins;
use common::worlds::entity_kind;

/// How long a sprint may show no new tick.
const STILL: Duration = Duration::from_secs(30);

/// A hard world saved in `dir`, with `ticks`, the plugin `test:ticks`, to sprint to the next
/// phantoms.
async fn start(dir: &Path, ticks: &plugins::Dir) -> Instance {
    let extra = format!(
        "{}difficulty = \"hard\"\nmobs = \"test:stock\"\n",
        world("creative", 0.5, Some(dir))
    );
    let config = plugins::config(ticks, &extra);
    Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap()
}

/// Makes the one player of the saved world `dir` as long awake as vanilla can count.
fn tire(dir: &Path) {
    let stats = std::fs::read_dir(dir.join("players/stats")).unwrap();
    let file = stats.map(|f| f.unwrap().path()).next().unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    let mut saved: serde_json::Value = serde_json::from_str(&text).unwrap();
    saved["stats"]["minecraft:custom"]["minecraft:time_since_rest"] = 10_000_000.into();
    std::fs::write(file, saved.to_string()).unwrap();
}

/// Sprints up to `ticks` ticks and says whether a phantom came. A slow machine takes minutes
/// for them, so only a sprint that stands still fails.
async fn sprint(ann: &mut TestClient, ticks: i64) -> bool {
    let phantom = entity_kind("phantom");
    let end = ann.time().unwrap().0 + ticks;
    ann.command(&format!("dash {ticks}")).await.unwrap();
    let (mut last, mut moved) = (0, clock::now());
    while ann.time().unwrap().0 < end {
        let now = ann.time().unwrap().0;
        if now != last {
            (last, moved) = (now, clock::now());
        }
        assert!(clock::since(moved) < STILL, "the sprint stands still");
        let got = ann.others_for(Duration::from_millis(200)).await.unwrap();
        let came = |o: &Other| matches!(o, Other::Spawned { kind, .. } if *kind == phantom);
        if got.iter().any(came) {
            return true;
        }
    }
    false
}

#[tokio::test]
async fn phantoms_come_to_the_tired_only_while_the_rule_holds() {
    let dir = tempfile::tempdir().unwrap();
    // Dropping it removes the plugin.
    let ticks = plugins::packages_of(&["orewyn_test_ticks", "orewyn_test_stock"]);
    let instance = start(dir.path(), &ticks).await;
    drop(joined(&instance, "Ann").await);
    instance.shutdown().await;
    tire(dir.path());

    let instance = start(dir.path(), &ticks).await;
    instance.command("gamerule advance_time false");
    instance.command("time set midnight");
    instance.command("gamerule spawn_phantoms false");
    let mut ann = joined(&instance, "Ann").await;
    ann.others_for(Duration::from_millis(1500)).await.unwrap();
    // A visit is due every 1200 to 2400 ticks, the first after one such wait.
    assert!(!sprint(&mut ann, 10_000).await);
    instance.command("gamerule spawn_phantoms true");
    // Each visit comes with a chance above a half.
    assert!(sprint(&mut ann, 40_000).await);
    instance.shutdown().await;
}
