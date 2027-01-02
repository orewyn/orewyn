//! Players see each other, in the game modes of their worlds (milestone 0.2.0).

use crate::common;

mod elytra;

use common::clients::only;
use common::inventory::wear_elytra;
use common::worlds::{join, others_until, seen_until, watch};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, Seen, TestClient};

/// An adventure world and a spectator one, both void.
const WORLDS: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
    [worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 4\n\
    [worlds.\"orewyn:lobby\"]\nspawn = [0.5, 64.0, 0.5]\ngame-mode = \"adventure\"\n";

type Place = (f64, f64, f64);

/// What the client sees of others up to `last`, without the positions that are sent again
/// from `was`: every 60 ticks one is, moved or not.
async fn news(client: &mut TestClient, was: Place, last: &Other) -> Vec<Other> {
    let mut got = others_until(client, |got| got.contains(last)).await;
    assert!(got.contains(last), "{got:?}");
    got.retain(|o| !matches!(o, Other::Moved { position, .. } if *position == was));
    got
}

fn posed(id: i32, flags: i8, pose: u8) -> Other {
    Other::Posed {
        id,
        flags,
        pose,
        shoulders: [0; 2],
    }
}

/// Waits until the client sees the player `id` with `item` in the slot: 0 main hand, 4 chest.
async fn wears(client: &mut TestClient, id: i32, slot: u8, item: &str) {
    let worn = (slot, Some(common::building::item(item)));
    let wears = |o: &Other| matches!(o, Other::Equipped { id: of, slots } if *of == id && slots.contains(&worn));
    let got = others_until(client, |got| got.iter().any(wears)).await;
    assert!(got.iter().any(wears), "{got:?}");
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
    let got = seen_until(&mut ann, |_, got| got.contains(&Seen::GameMode(2))).await;
    assert!(got.contains(&Seen::GameMode(2)), "{joined:?} {got:?}");
    instance.shutdown().await;
}

/// Bob, who stands at `here`, sneaks, sprints and glides, and Ann sees each pose.
async fn poses(
    instance: &Instance,
    ann: &mut TestClient,
    bob: &mut TestClient,
    id: i32,
    here: Place,
) {
    bob.sneak(true).await.unwrap();
    assert_eq!(news(ann, here, &posed(id, 2, 5)).await, [posed(id, 2, 5)]);
    bob.sneak(false).await.unwrap();
    bob.sprint(true).await.unwrap();
    let got = news(ann, here, &posed(id, 8, 0)).await;
    assert_eq!(got.last(), Some(&posed(id, 8, 0)));
    bob.sprint(false).await.unwrap();
    news(ann, here, &posed(id, 0, 0)).await;
    // Nobody glides on nothing: Bob is told that he stands, and Ann sees what he does next.
    bob.glide().await.unwrap();
    news(bob, here, &posed(id, 0, 0)).await;
    bob.sneak(true).await.unwrap();
    let got = news(ann, here, &posed(id, 2, 5)).await;
    assert!(!got.contains(&posed(id, -128, 1)), "{got:?}");
    bob.sneak(false).await.unwrap();
    news(ann, here, &posed(id, 0, 0)).await;
    wear_elytra(instance, bob, "Bob").await;
    bob.glide().await.unwrap();
    let got = news(ann, here, &posed(id, -128, 1)).await;
    assert_eq!(got.last(), Some(&posed(id, -128, 1)), "{got:?}");
}

#[tokio::test]
async fn players_see_each_other_appear_move_pose_leave_view_and_disconnect() {
    // A test package with no plugin that does anything.
    let instance = common::plugins::start(&only(""), WORLDS).await;
    let (mut ann, ann_joined) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;

    let listed =
        |o: &Other| matches!(o, Other::Listed { name: Some(n), mode: Some(2), .. } if n == "Bob");
    let spawns = |o: &Other| matches!(o, Other::Spawned { .. });
    let got = others_until(&mut ann, |got| {
        got.iter().any(listed) && got.iter().any(spawns)
    })
    .await;
    assert!(got.iter().any(listed), "{got:?}");
    let (bob_id, at) = spawned(&got);
    assert_eq!(at, (0.5, 64.0, 0.5));
    assert_ne!(bob_id, ann_joined.entity_id);
    let got = others_until(&mut bob, |got| got.iter().any(spawns)).await;
    assert_eq!(spawned(&got).0, ann_joined.entity_id);

    let here = (3.5, 64.0, 1.5);
    bob.move_to(here.0, here.1, here.2).await.unwrap();
    let moved = Other::Moved {
        id: bob_id,
        position: here,
        rotation: (0.0, 0.0),
    };
    assert_eq!(news(&mut ann, at, &moved).await, [moved]);

    poses(&instance, &mut ann, &mut bob, bob_id, here).await;

    // Four chunks of view: 200 blocks away is out of it.
    bob.move_to(200.0, 64.0, 0.5).await.unwrap();
    let gone = Other::Removed(vec![bob_id]);
    assert_eq!(
        news(&mut ann, here, &gone).await,
        std::slice::from_ref(&gone)
    );
    bob.move_to(5.0, 64.0, 0.5).await.unwrap();
    let got = others_until(&mut ann, |got| got.iter().any(spawns)).await;
    assert_eq!(spawned(&got).0, bob_id);

    drop(bob);
    let unlisted = |o: &Other| matches!(o, Other::Unlisted(_));
    let got = others_until(&mut ann, |got| {
        got.contains(&gone) && got.iter().any(unlisted)
    })
    .await;
    assert!(got.contains(&gone), "{got:?}");
    assert!(got.iter().any(unlisted), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_glide_ends_on_the_players_own_client_when_it_lands() {
    // A test package with no plugin that does anything.
    let instance = common::plugins::start(&common::scene::add(only("")), WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, joined) = join(&instance, "Bob").await;
    let id = joined.entity_id;
    wear_elytra(&instance, &mut bob, "Bob").await;
    bob.glide().await.unwrap();
    news(&mut ann, (0.5, 64.0, 0.5), &posed(id, -128, 1)).await;
    let standing = posed(id, 0, 0);
    // The glide is on: nothing told Bob otherwise.
    let got = watch(&instance, &mut bob, |_| true).await;
    assert!(!got.contains(&standing), "{got:?}");
    // On the ground again. Only the instance can tell the client that it no longer glides.
    bob.move_to(1.5, 64.0, 0.5).await.unwrap();
    let got = others_until(&mut bob, |got| got.contains(&standing)).await;
    assert!(got.contains(&standing), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_elytra_put_on_with_a_right_click_glides() {
    let instance = common::plugins::start(&common::scene::add(only("")), WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, joined) = join(&instance, "Bob").await;
    let id = joined.entity_id;
    common::scene::give(&instance, "Bob", "elytra", 1);
    wears(&mut ann, id, 0, "elytra").await;
    bob.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    wears(&mut ann, id, 4, "elytra").await;
    bob.glide().await.unwrap();
    news(&mut ann, (0.5, 64.0, 0.5), &posed(id, -128, 1)).await;
    // A refused glide gives the player its flags back; an accepted one needs no answer.
    let got = watch(&instance, &mut bob, |_| true).await;
    assert!(!got.contains(&posed(id, 0, 0)), "{got:?}");
    instance.shutdown().await;
}
