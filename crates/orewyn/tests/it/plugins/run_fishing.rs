//! A plugin runs fishing with `vanilla:fishing` off: it watches the bobber, puts a bite on the
//! line, rolls a catch and the player reels it in (issue #1605).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::{Duration, Instant};

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::fishing::{pool_on, use_rod};
use common::building::{item, providers, world};
use common::inventory::Player;
use common::plugins;
use common::worlds::others_until;

/// Looks east and a little down, into the pool.
const EAST: (f32, f32) = (-90.0, 20.0);

/// The pool, with the test plugin in the place of `vanilla:fishing`. Ann is an operator, so
/// the commands she repeats while waiting are not spam.
async fn pool() -> (
    Instance,
    Player,
    TestClient,
    plugins::Dir,
    common::lists::Lists,
) {
    let dir = plugins::package_of("orewyn_test_fishing").toggle("vanilla:fishing", false);
    let physics = "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\ngenerator";
    let extra = world("survival", 0.5, None).replace("generator", physics);
    let lists = common::lists::Lists::new("run-fishing");
    let config = plugins::config(&dir, &format!("{}{extra}", lists.toml()));
    common::logs::capture();
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    let (instance, ann, bob) = Box::pin(pool_on(instance)).await;
    (instance, ann, bob, dir, lists)
}

/// Runs `command` as Ann until she is told each of `wanted`.
async fn told(ann: &mut Player, command: &str, wanted: &[&str]) {
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut heard = Vec::new();
    while !wanted.iter().all(|w| heard.iter().any(|m| m == w)) {
        assert!(Instant::now() < deadline, "no {wanted:?} in {heard:?}");
        ann.client.command(command).await.unwrap();
        heard = ann.wait(300).await;
    }
}

fn biting(seen: &[Other]) -> bool {
    seen.iter().any(|o| {
        matches!(o, Other::Described { values, .. }
            if values.iter().any(|(i, v)| *i == 9
                && matches!(v, EntityDataValue::Boolean { value: true })))
    })
}

#[tokio::test]
async fn a_plugin_runs_fishing() {
    let (instance, mut ann, mut bob, _dir, _lists) = pool().await;
    told(&mut ann, "line", &["line none", "cast 0 removed 0"]).await;
    use_rod(&mut ann, EAST, 1).await;
    let settled = "line lure=3 luck=0 wet=true still=true biting=false";
    told(&mut ann, "line", &[settled, "cast 1 removed 0"]).await;

    told(&mut ann, "probe", &["boxes true false", "rain false false"]).await;
    instance.command("weather rain");
    told(&mut ann, "probe", &["rain true false"]).await;

    ann.client.command("bait").await.unwrap();
    let got = others_until(&mut bob, biting).await;
    assert!(biting(&got), "{got:?}");
    ann.client.command("slack").await.unwrap();
    told(&mut ann, "line", &[settled]).await;

    ann.client.command("bait").await.unwrap();
    others_until(&mut bob, biting).await;
    use_rod(&mut ann, EAST, 2).await;
    ann.until(|a| {
        a.own.total(item("cod")) == 1
            && a.own.total(item("diamond")) == 1
            && a.experience.is_some_and(|(_, t)| t == 7)
    })
    .await;
    let rod = ann.own.slots.iter().find(|(slot, _)| *slot == 36);
    assert_eq!(rod.map(|(_, s)| s.damage), Some(5), "{:?}", ann.own);
    told(&mut ann, "line", &["line none", "cast 1 removed 1"]).await;
    told(&mut ann, "earned", &["earned true 1"]).await;
    instance.shutdown().await;
}
