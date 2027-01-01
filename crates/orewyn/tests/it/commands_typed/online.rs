//! `ctx.players` and the broadcasts of the SDK.

use crate::common::clients::only;
use crate::common::lists::Lists;
use crate::common::plugins::Dir;
use crate::common::scene::{self, In, Stage as _};
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::commands::replies::reply;
use crate::commands::{ann_and_bob, commands_in};
use crate::common;
use common::answers::seen_until;
use common::worlds::{message, nothing_for};
use orewyn::tools::testclient::auth::offline_uuid;

/// Ann gets the message, and Bob gets it too or, if `both` is false, does not.
async fn heard(ann: &mut TestClient, bob: &mut TestClient, text: &str, both: bool) {
    let wanted = message(text);
    seen_until(ann, |got| got.contains(&wanted)).await;
    if both {
        seen_until(bob, |got| got.contains(&wanted)).await;
    } else {
        nothing_for(bob, 600, |s| *s == wanted).await;
    }
}

/// [`with_commands`] with the scene plugin.
async fn with_scene(name: &str) -> (Lists, Dir, Instance) {
    commands_in(name, scene::add(only("test:commands"))).await
}

/// Teleports Bob, and waits until he is told.
async fn teleport_bob(instance: &Instance, bob: &mut TestClient, to: &str) {
    In(instance, "orewyn:lobby").arrange("teleport", &format!("Bob {to}"));
    let moved = |got: &[Seen]| got.iter().any(|s| matches!(s, Seen::Teleport { .. }));
    seen_until(bob, moved).await;
}

#[tokio::test]
async fn a_plugin_finds_a_player_by_name_and_uuid_with_their_place() {
    let (_lists, _dir, instance) = with_scene("find").await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    teleport_bob(&instance, &mut bob, "10 70 10 90 45").await;
    let uuid = offline_uuid("Bob");
    let expected = [message(&format!("Bob {uuid} at 10.5 70.0 10.5 90 45 true"))];
    assert_eq!(reply(&mut ann, "whereis bOB").await, expected);
    assert_eq!(reply(&mut ann, &format!("whereis {uuid}")).await, expected);
    assert_eq!(reply(&mut ann, "whereis Zed").await, [message("no Zed")]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_broadcast_reaches_all_a_world_or_those_near() {
    let (_lists, _dir, instance) = with_scene("shout").await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    teleport_bob(&instance, &mut bob, "20 64 0").await;
    ann.command("hail 5").await.unwrap();
    heard(&mut ann, &mut bob, "to the near", false).await;
    ann.command("hail 30").await.unwrap();
    heard(&mut ann, &mut bob, "to the near", true).await;
    ann.command("relocate Bob orewyn:arena").await.unwrap();
    let arrived = |got: &[Seen]| got.iter().any(|s| matches!(s, Seen::Respawn { .. }));
    seen_until(&mut bob, arrived).await;
    ann.command("hail 0").await.unwrap();
    heard(&mut ann, &mut bob, "to the world", false).await;
    ann.command("hail").await.unwrap();
    heard(&mut ann, &mut bob, "to all", true).await;
    instance.shutdown().await;
}
