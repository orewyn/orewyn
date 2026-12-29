//! `ctx.players` and the broadcasts of the SDK.

use orewyn::tools::testclient::TestClient;

use crate::commands::{ann_and_bob, with_commands};
use crate::common;
use common::lists::run;
use common::worlds::{message, seen};
use orewyn::tools::testclient::auth::offline_uuid;

/// Which of the two clients got the message.
async fn heard(ann: &mut TestClient, bob: &mut TestClient, text: &str) -> (bool, bool) {
    let wanted = message(text);
    let (a, b) = (seen(ann, 600).await, seen(bob, 600).await);
    (a.contains(&wanted), b.contains(&wanted))
}

#[tokio::test]
async fn a_plugin_finds_a_player_by_name_and_uuid_with_their_place() {
    let (_lists, _dir, instance) = with_commands("find").await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    ann.command("tp Bob 10 70 10 90 45").await.unwrap();
    seen(&mut bob, 800).await;
    seen(&mut ann, 200).await;
    let uuid = offline_uuid("Bob");
    let expected = [message(&format!("Bob {uuid} at 10.5 70.0 10.5 90 45 true"))];
    assert_eq!(run(&mut ann, "whereis bOB").await, expected);
    assert_eq!(run(&mut ann, &format!("whereis {uuid}")).await, expected);
    assert_eq!(run(&mut ann, "whereis Zed").await, [message("no Zed")]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_broadcast_reaches_all_a_world_or_those_near() {
    let (_lists, _dir, instance) = with_commands("shout").await;
    let (mut ann, mut bob) = ann_and_bob(&instance).await;
    ann.command("tp Bob 20 64 0").await.unwrap();
    seen(&mut bob, 800).await;
    seen(&mut ann, 200).await;
    ann.command("hail 5").await.unwrap();
    assert_eq!(
        heard(&mut ann, &mut bob, "to the near").await,
        (true, false)
    );
    ann.command("hail 30").await.unwrap();
    assert_eq!(heard(&mut ann, &mut bob, "to the near").await, (true, true));
    ann.command("relocate Bob orewyn:arena").await.unwrap();
    seen(&mut bob, 1500).await;
    seen(&mut ann, 200).await;
    ann.command("hail 0").await.unwrap();
    assert_eq!(
        heard(&mut ann, &mut bob, "to the world").await,
        (true, false)
    );
    ann.command("hail").await.unwrap();
    assert_eq!(heard(&mut ann, &mut bob, "to all").await, (true, true));
    instance.shutdown().await;
}
