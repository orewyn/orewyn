//! The time of each world: `time` changes it, a client sees it and a saved
//! world keeps it (milestone 0.2.4).

use crate::common;
use crate::common::scene;

use std::path::Path;

use common::answers::up_to_now;
use common::building::{self, passes};
use common::clients::only;
use common::holds::until_holds;
use common::plugins;
use common::scene::{self, Stage as _};
use common::worlds::{TWO_WORLDS, hears_only, join, message};
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

/// The time of day, once the client is told one that `holds`.
async fn day_when(client: &mut TestClient, holds: impl Fn(i64) -> bool) -> i64 {
    until_holds(client, |c| c.time().is_some_and(|t| holds(t.1))).await;
    client.time().unwrap().1
}

#[tokio::test]
async fn time_changes_the_day_of_a_world() {
    let instance = common::start(&format!(
        "{}online-mode = false\n{TWO_WORLDS}",
        scene::line()
    ))
    .await;
    let (mut ann, _) = join(&instance, "Ann").await;
    instance.command("time set night");
    let night = day_when(&mut ann, |day| day >= 13_000).await;
    assert_eq!(night, 13_000);
    instance.command("time add 100");
    let after = day_when(&mut ann, |day| day >= night + 100).await;
    assert_eq!(after, night + 100);
    instance.shutdown().await;
}

/// The sky is as dim as the time says at once, not from the next tick of blocks on, of
/// which a frozen game has none.
#[tokio::test]
async fn a_time_that_is_set_dims_the_sky_at_once() {
    let config = building::world("creative", 0.5, None);
    let instance = scene::start(&config, "stone").await;
    let mut ann = building::joined(&instance, "Ann").await;
    instance.arrange("fill", "1 63 1 1 63 1 daylight_detector");
    scene::freeze(&instance, true);
    scene::time(&instance, 18_000);
    day_when(&mut ann, |day| day == 18_000).await;
    // A click inverts it, and it reads the sky again. At midnight the sky light is 4.
    ann.use_item_on([1, 63, 1], BlockFace::Up, 1).await.unwrap();
    passes(
        &mut ann,
        [1, 63, 1],
        "daylight_detector[inverted=true,power=11]",
    )
    .await;
    instance.shutdown().await;
}

async fn saved_world(world: &Path) -> Instance {
    common::start(&format!(
        "online-mode = false\n[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
         storage = \"vanilla:anvil\"\npath = {:?}\n",
        world.display().to_string()
    ))
    .await
}

#[tokio::test]
async fn the_time_of_a_saved_world_survives_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let instance = saved_world(dir.path()).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    instance.command("time set midnight");
    day_when(&mut ann, |day| day >= 18_000).await;
    drop(ann);
    instance.shutdown().await;
    let instance = saved_world(dir.path()).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let day = day_when(&mut ann, |_| true).await;
    assert!((18_000..18_400).contains(&day), "{day}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_reads_the_time_of_a_world() {
    let dir = scene::add(only("test:commands"));
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    instance.command("time set 48000");
    // The console sets the default world, where Ann is.
    day_when(&mut ann, |day| day >= 48_000).await;
    up_to_now(&instance, &mut ann).await;
    ann.command("clock").await.unwrap();
    hears_only(&mut ann, &message("day 2")).await;
    instance.shutdown().await;
}
