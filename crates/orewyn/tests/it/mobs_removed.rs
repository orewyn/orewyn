//! The core has no mobs of its own: a world that names the old `vanilla:mobs` is told what to
//! install, and without a mob plugin no mob appears by itself.

use orewyn::instance::Instance;
use orewyn::tools::testclient::Other;

use crate::common;
use common::building::{joined, plain, start, world};
use common::worlds::no_others_for;

#[tokio::test]
async fn a_world_that_names_the_old_mobs_stops_the_start_and_says_what_to_install() {
    let config = plain("[worlds.\"orewyn:world\"]\nmobs = \"vanilla:mobs\"\n");
    let error = Instance::start(&config)
        .await
        .err()
        .expect("the start stops");
    let error = format!("{error:#}");
    assert!(error.contains("`fallow:mobs`"), "{error}");
}

#[tokio::test]
async fn without_a_mob_plugin_no_mob_appears_by_itself() {
    // Survival, at night, on grass: where vanilla would spawn both animals and monsters.
    let instance = start(&world("survival", 0.5, None), "grass_block").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("time set midnight");
    let spawned = |o: &Other| matches!(o, Other::Spawned { .. });
    no_others_for(&mut ann, 5_000, spawned).await;
    instance.shutdown().await;
}
