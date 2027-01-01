//! A plugin puts a parrot on a player's shoulder and takes it off again, and the shoulder is
//! shown and saved (issue #2508).

use crate::common::scene;
use std::path::Path;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::mobs_hurt::{next, spawned};
use common::building::{joined, providers, world};
use common::worlds::join;
use common::{logs, plugins};

/// What the client is told of a parrot of variant 2 on a shoulder.
const VARIANT_2: i32 = 3;

async fn started(dir: &plugins::Dir, path: &Path) -> Instance {
    let physics = "physics = \"vanilla:physics\"\ngenerator";
    let extra = world("survival", 0.5, Some(path)).replace("generator", physics);
    let config = plugins::config(dir, &extra);
    Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap()
}

/// Waits until `bob` is told that someone's left shoulder holds `parrot`.
async fn sees(bob: &mut TestClient, parrot: i32) {
    next(bob, |seen| {
        seen.iter()
            .any(|o| matches!(o, Other::Posed { shoulders, .. } if shoulders[0] == parrot))
    })
    .await;
}

#[tokio::test]
async fn a_parrot_on_a_shoulder_is_shown_kept_and_comes_back_as_it_was() {
    logs::capture();
    let dir = scene::add(plugins::package_of("orewyn_test_shoulders"));
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join("world");
    let instance = started(&dir, &path).await;
    let mut ann = joined(&instance, "Ann").await;
    scene::summon(&instance, "parrot", [2.5, 63.0, 2.5], "{Variant:2,NoAI:1b}");
    let seen = next(&mut ann, |s| spawned(s, "parrot").len() == 1).await;
    let parrot = spawned(&seen, "parrot")[0];
    instance.command("perch @e[type=parrot]");
    next(&mut ann, |s| {
        s.iter()
            .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&parrot)))
    })
    .await;
    let (mut bob, _) = join(&instance, "Bob").await;
    sees(&mut bob, VARIANT_2).await;

    // One who rejoins still has it.
    drop(ann);
    let mut ann = joined(&instance, "Ann").await;
    sees(&mut bob, VARIANT_2).await;

    // And so after a restart.
    drop(ann);
    drop(bob);
    instance.shutdown().await;
    let instance = started(&dir, &path).await;
    ann = joined(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    sees(&mut bob, VARIANT_2).await;

    // Ann joined first, so the plugin takes it from Ann.
    instance.command("shake");
    let seen = next(&mut ann, |s| !spawned(s, "parrot").is_empty()).await;
    assert_eq!(spawned(&seen, "parrot").len(), 1);
    sees(&mut bob, 0).await;
    // The same parrot, which the plugin can put back.
    instance.command("perch @e[type=parrot]");
    sees(&mut bob, VARIANT_2).await;
    instance.command("peek");
    let said = common::worlds::messages_until(
        &mut ann,
        "shoulder Some(2)",
        std::time::Duration::from_secs(10),
    )
    .await;
    assert!(said.iter().any(|m| m == "shoulder Some(2)"), "{said:?}");
    instance.shutdown().await;
}
