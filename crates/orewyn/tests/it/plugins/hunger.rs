//! `orewyn:player/exertion` and `damage`: a plugin hears what a player spent, sets its food
//! and starves it (issue #1544).

use std::time::Duration;

use orewyn::tools::testclient::Fought;

use crate::common;
use crate::common::clock;

use common::plugins;
use common::worlds::{fought_until, join, seen};

const SURVIVAL: &str = "gamemode = \"survival\"\n[worlds]\ndefault = \"orewyn:lobby\"\n\
    [worlds.\"orewyn:lobby\"]\nspawn = [0.5, 64.0, 0.5]\n";

#[tokio::test]
async fn a_plugin_hears_what_a_player_spends_and_decides_its_food_and_starving() {
    let dir = plugins::package_of("orewyn_test_hunger");
    let instance = plugins::start(&dir, SURVIVAL).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 1000).await;

    ann.sprint(true).await.unwrap();
    ann.move_to(3.5, 64.0, 0.5).await.unwrap();
    // 3 blocks of sprinting cost 0.3 exhaustion at vanilla's 0.1 a block.
    let fed = |f: &Fought| matches!(f, Fought::Food { food: 13, .. });
    let fought = fought_until(&mut ann, |got| got.iter().any(fed)).await;
    assert!(fought.iter().any(fed), "{fought:?}");

    ann.sprint(false).await.unwrap();
    ann.move_in_air(3.5, 64.4, 0.5).await.unwrap();
    // A jump costs 0.05 exhaustion, which the plugin turns into 4 damage.
    let hurt = Fought::Health(16.0);
    let fought = fought_until(&mut ann, |got| got.contains(&hurt)).await;
    assert!(fought.contains(&Fought::Health(16.0)), "{fought:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_comes_back_with_the_food_that_it_left_with() {
    let dir = plugins::package_of("orewyn_test_hunger");
    let folder = tempfile::tempdir().unwrap();
    let config = format!(
        "{SURVIVAL}storage = \"vanilla:anvil\"\npath = {:?}\n",
        folder.path().join("world")
    );
    let instance = plugins::start(&dir, &config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 1000).await;
    ann.sprint(true).await.unwrap();
    ann.move_to(3.5, 64.0, 0.5).await.unwrap();
    let fed = |f: &Fought| matches!(f, Fought::Food { food: 13, .. });
    let fought = fought_until(&mut ann, |got| got.iter().any(fed)).await;
    assert!(fought.iter().any(fed), "{fought:?}");
    drop(ann);
    clock::sleep(Duration::from_millis(500)).await;

    let (mut ann, _) = join(&instance, "Ann").await;
    let fought = fought_until(&mut ann, |got| got.iter().any(fed)).await;
    assert!(fought.iter().any(fed), "{fought:?}");
    instance.shutdown().await;
}
