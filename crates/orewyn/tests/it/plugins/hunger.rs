//! `orewyn:player/exertion` and `damage`: a plugin hears what a player spent, sets its food
//! and starves it (issue #1544).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::tools::testclient::{Fought, TestClient};

use crate::common;

use common::plugins;
use common::worlds::join;

const SURVIVAL: &str = "gamemode = \"survival\"\n[worlds]\ndefault = \"orewyn:lobby\"\n\
    [worlds.\"orewyn:lobby\"]\nspawn = [0.5, 64.0, 0.5]\n";

async fn watch(client: &mut TestClient) -> Vec<Fought> {
    client.fought_for(Duration::from_secs(1)).await.unwrap()
}

#[tokio::test]
async fn a_plugin_hears_what_a_player_spends_and_decides_its_food_and_starving() {
    let dir = plugins::package_of("orewyn_test_hunger");
    let instance = plugins::start(&dir, SURVIVAL).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    watch(&mut ann).await;

    ann.sprint(true).await.unwrap();
    ann.move_to(3.5, 64.0, 0.5).await.unwrap();
    let fought = watch(&mut ann).await;
    // 3 blocks of sprinting cost 0.3 exhaustion at vanilla's 0.1 a block.
    assert!(
        fought
            .iter()
            .any(|f| matches!(f, Fought::Food { food: 13, .. })),
        "{fought:?}"
    );

    ann.sprint(false).await.unwrap();
    ann.move_in_air(3.5, 64.4, 0.5).await.unwrap();
    // A jump costs 0.05 exhaustion, which the plugin turns into 4 damage.
    let fought = watch(&mut ann).await;
    assert!(fought.contains(&Fought::Health(16.0)), "{fought:?}");
    instance.shutdown().await;
}
