//! Players see each other, in the game modes of their worlds (milestone 0.2.0).

use crate::common;
use crate::common::clock::InGame;

use std::time::Duration;

use common::clients::only;
use common::inventory::wear_elytra;
use common::worlds::{join, seen};
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, Seen, TestClient};

/// An adventure world and a spectator one, both void.
const WORLDS: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
    [worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 4\n\
    [worlds.\"orewyn:lobby\"]\nspawn = [0.5, 64.0, 0.5]\ngame-mode = \"adventure\"\n";

async fn others(client: &mut TestClient) -> Vec<Other> {
    client.others_in(Duration::from_millis(500)).await.unwrap()
}

/// The same without positions: every 60 ticks one is sent again, moved or not.
async fn poses(client: &mut TestClient) -> Vec<Other> {
    let mut got = others(client).await;
    got.retain(|o| !matches!(o, Other::Moved { .. }));
    got
}

fn spawned(of: &[Other]) -> (i32, (f64, f64, f64)) {
    of.iter()
        .find_map(|o| match o {
            Other::Spawned { id, position, .. } => Some((*id, *position)),
            _ => None,
        })
        .unwrap_or_else(|| panic!("nobody appeared: {of:?}"))
}

#[tokio::test]
async fn a_world_with_a_game_mode_gives_it_to_the_player() {
    // A test package with no plugin that does anything.
    let instance = common::plugins::start(&only(""), WORLDS).await;
    let (mut ann, joined) = join(&instance, "Ann").await;
    let got = seen(&mut ann, 500).await;
    assert!(got.contains(&Seen::GameMode(2)), "{joined:?} {got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn players_see_each_other_appear_move_pose_leave_view_and_disconnect() {
    // A test package with no plugin that does anything.
    let instance = common::plugins::start(&only(""), WORLDS).await;
    let (mut ann, ann_joined) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;

    let got = others(&mut ann).await;
    assert!(
        got.iter()
            .any(|o| matches!(o, Other::Listed { name: Some(n), mode: Some(2), .. } if n == "Bob")),
        "{got:?}"
    );
    let (bob_id, at) = spawned(&got);
    assert_eq!(at, (0.5, 64.0, 0.5));
    assert_ne!(bob_id, ann_joined.entity_id);
    let (ann_id, _) = spawned(&others(&mut bob).await);
    assert_eq!(ann_id, ann_joined.entity_id);

    bob.move_to(3.5, 64.0, 1.5).await.unwrap();
    assert_eq!(
        others(&mut ann).await,
        [Other::Moved {
            id: bob_id,
            position: (3.5, 64.0, 1.5),
            rotation: (0.0, 0.0),
        }]
    );

    bob.sneak(true).await.unwrap();
    let posed = |flags, pose| Other::Posed {
        id: bob_id,
        flags,
        pose,
        shoulders: [0; 2],
    };
    assert_eq!(poses(&mut ann).await, [posed(2, 5)]);
    bob.sneak(false).await.unwrap();
    bob.sprint(true).await.unwrap();
    let got = poses(&mut ann).await;
    assert_eq!(got.last(), Some(&posed(8, 0)));
    bob.sprint(false).await.unwrap();
    // Nobody glides on nothing.
    bob.glide().await.unwrap();
    assert!(!poses(&mut ann).await.contains(&posed(-128, 1)));
    wear_elytra(&instance, &mut bob, "Bob").await;
    bob.glide().await.unwrap();
    let got = poses(&mut ann).await;
    assert_eq!(got.last(), Some(&posed(-128, 1)), "{got:?}");

    // Four chunks of view: 200 blocks away is out of it.
    bob.move_to(200.0, 64.0, 0.5).await.unwrap();
    assert_eq!(others(&mut ann).await, [Other::Removed(vec![bob_id])]);
    bob.move_to(5.0, 64.0, 0.5).await.unwrap();
    assert_eq!(spawned(&others(&mut ann).await).0, bob_id);

    drop(bob);
    let got = others(&mut ann).await;
    assert!(got.contains(&Other::Removed(vec![bob_id])), "{got:?}");
    assert!(
        got.iter().any(|o| matches!(o, Other::Unlisted(_))),
        "{got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_glide_ends_on_the_players_own_client_when_it_lands() {
    // A test package with no plugin that does anything.
    let instance = common::plugins::start(&only(""), WORLDS).await;
    let (mut bob, joined) = join(&instance, "Bob").await;
    wear_elytra(&instance, &mut bob, "Bob").await;
    bob.glide().await.unwrap();
    others(&mut bob).await;
    // On the ground again. Only the instance can tell the client that it no longer glides.
    bob.move_to(1.5, 64.0, 0.5).await.unwrap();
    let got = others(&mut bob).await;
    let standing = Other::Posed {
        id: joined.entity_id,
        flags: 0,
        pose: 0,
        shoulders: [0; 2],
    };
    assert!(got.contains(&standing), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_elytra_put_on_with_a_right_click_glides() {
    let instance = common::plugins::start(&only(""), WORLDS).await;
    let (mut bob, joined) = join(&instance, "Bob").await;
    instance.command("give Bob elytra");
    others(&mut bob).await;
    bob.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    others(&mut bob).await;
    bob.glide().await.unwrap();
    // A refused glide gives the player its flags back; an accepted one needs no answer.
    let got = others(&mut bob).await;
    let standing = Other::Posed {
        id: joined.entity_id,
        flags: 0,
        pose: 0,
        shoulders: [0; 2],
    };
    assert!(!got.contains(&standing), "{got:?}");
    instance.shutdown().await;
}
