//! A plugin leaves one player out of a level event and a sound at a place.

use crate::common;

use common::answers::seen_until;
use common::clients::only_in;
use common::worlds::{join, message, nothing_for};
use common::{packages, plugins};
use orewyn::tools::testclient::{Seen, TestClient};

const WORLD: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
    generator = \"test:flat\"\nspawn = [0.5, 64.0, 0.5]\n";

fn level_event(seen: &Seen) -> bool {
    matches!(seen, Seen::LevelEvent(3003, (2, 63, 2), 0, false))
}

fn sound(seen: &Seen) -> bool {
    matches!(seen, Seen::PlayedSound { name, .. } if name == "minecraft:item.honeycomb.wax_on")
}

/// Joins and reads past what `test:sounds` does to a player who joins.
async fn joined(instance: &orewyn::instance::Instance, name: &str) -> TestClient {
    let (mut client, _) = join(instance, name).await;
    let last = message("32: at most 32 sounds a tick for one player");
    seen_until(&mut client, |got| got.contains(&last)).await;
    client
}

#[tokio::test]
async fn a_plugin_leaves_one_player_out_of_a_level_event_and_a_sound() {
    let dirs = packages::packages_of(&["orewyn_test_clients", "orewyn_test_flat"]);
    let instance = plugins::start(&only_in(dirs, "test:sounds"), WORLD).await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;

    ann.command("predicted").await.unwrap();
    seen_until(&mut bob, |got| {
        got.iter().any(level_event) && got.iter().any(sound)
    })
    .await;
    // Ann hears back from the same call, and gets neither of the two.
    let done = message("predicted");
    let mut seen = seen_until(&mut ann, |got| got.contains(&done)).await;
    seen.extend(
        ann.seen_for(std::time::Duration::from_millis(500))
            .await
            .unwrap(),
    );
    assert!(!seen.iter().any(|s| level_event(s) || sound(s)), "{seen:?}");

    // Bob does not see Ann any more, so does not hear what Ann does.
    ann.command("unseen").await.unwrap();
    let hidden = message("unseen");
    seen_until(&mut ann, |got| got.contains(&hidden)).await;
    ann.command("predicted").await.unwrap();
    seen_until(&mut ann, |got| got.contains(&done)).await;
    nothing_for(&mut bob, 800, |s| level_event(s) || sound(s)).await;
    instance.shutdown().await;
}
