//! The yaw and pitch of the world spawn point, as a client that appears there sees them.

use orewyn::tools::testclient::Seen;

use crate::common;
use common::building::start;
use common::plugins;
use common::rcon::{self, CONFIG};
use common::worlds::{join, next_seen};
use orewyn::instance::Instance;

#[tokio::test]
async fn setworldspawn_keeps_the_angle_over_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    // No `spawn`, so that the save says where players appear.
    let config = format!(
        "{CONFIG}[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
         generator = \"test:flat\"\nstorage = \"vanilla:anvil\"\npath = {:?}\n",
        dir.path().join("world")
    );
    let instance = start(&config, "stone").await;
    let mut rcon = rcon::logged_in(&instance).await;
    // A yaw past a half turn is the same direction, as in vanilla.
    rcon.run("setworldspawn 4 63 4 450 15").await;
    let (_ann, joined) = join(&instance, "Ann").await;
    assert_eq!(joined.rotation, (90.0, 15.0));
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let (_bob, joined) = join(&instance, "Bob").await;
    assert_eq!(joined.rotation, (90.0, 15.0));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_moved_to_a_world_looks_the_way_a_plugin_set_its_spawn_point() {
    let dir = plugins::package_of("orewyn_test_world_settings");
    let config = plugins::config(&dir, "[worlds]\nview-distance = 2\n");
    let instance = Instance::start(&config).await.unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    let looked = loop {
        if let Seen::Respawn { rotation, .. } = next_seen(&mut ann).await {
            break rotation;
        }
    };
    assert_eq!(looked, (90.0, 15.0));
    instance.shutdown().await;
}
