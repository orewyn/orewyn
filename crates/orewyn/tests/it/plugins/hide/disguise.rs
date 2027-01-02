//! Showing players as other entities to chosen viewers (ADR-3725).

use crate::common;

use std::slice::from_ref;

use common::clients::only;
use common::plugins;
use common::worlds::{entity_kind, join, message, no_others_for, others_until, seen_until};
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::protocol::Uuid;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, Seen, TestClient};

const SNEAKING: i8 = 0x02;
const CROUCHING: u8 = 5;

const SURVIVAL: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
    gamemode = \"survival\"\n\
    [worlds]\ndefault = \"orewyn:lobby\"\n\
    [worlds.\"orewyn:lobby\"]\nspawn = [0.5, 64.0, 0.5]\n";

/// The entity ID and kind of the last spawn of `who`.
fn spawned(got: &[Other], who: Uuid) -> Option<(i32, i32)> {
    got.iter().rev().find_map(|o| match o {
        Other::Spawned { id, uuid, kind, .. } if *uuid == who => Some((*id, *kind)),
        _ => None,
    })
}

/// What `client` sees up to a spawn of `who` as `kind`, and its entity ID.
async fn appears(client: &mut TestClient, who: &str, kind: &str) -> i32 {
    let (uuid, kind) = (offline_uuid(who), entity_kind(kind));
    let done = |got: &[Other]| spawned(got, uuid).is_some_and(|(_, k)| k == kind);
    let got = others_until(client, done).await;
    assert!(done(&got), "{who}: {got:?}");
    spawned(&got, uuid).map_or(0, |(id, _)| id)
}

fn swung(o: &Other, who: i32) -> bool {
    matches!(o, Other::Swung { id, .. } if *id == who)
}

fn crouched(got: &[Other], who: i32) -> bool {
    got.iter().any(|o| {
        matches!(o, Other::Posed { id, flags, pose, .. }
            if *id == who && *flags & SNEAKING != 0 && *pose == CROUCHING)
    })
}

fn moved(got: &[Other], who: i32) -> bool {
    got.iter()
        .any(|o| matches!(o, Other::Moved { id, .. } if *id == who))
}

#[tokio::test]
async fn one_viewer_sees_another_kind_that_moves_sneaks_swings_and_can_be_hit() {
    let dir = only("test:hide").toggle("test:hits", true);
    let instance = plugins::start(&dir, SURVIVAL).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let (mut carl, _) = join(&instance, "Carl").await;
    let bob_id = appears(&mut ann, "Bob", "player").await;
    appears(&mut carl, "Bob", "player").await;

    ann.command("vis disguise Bob cow").await.unwrap();
    assert_eq!(appears(&mut ann, "Bob", "cow").await, bob_id);
    let bob_spawns = |o: &Other| spawned(from_ref(o), offline_uuid("Bob")).is_some();
    no_others_for(&mut carl, 600, bob_spawns).await;

    bob.sneak(true).await.unwrap();
    let got = others_until(&mut ann, |got| crouched(got, bob_id)).await;
    assert!(crouched(&got, bob_id), "{got:?}");
    bob.move_to(1.5, 64.0, 0.5).await.unwrap();
    let got = others_until(&mut ann, |got| moved(got, bob_id)).await;
    assert!(moved(&got, bob_id), "{got:?}");
    bob.swing().await.unwrap();
    let got = others_until(&mut ann, |got| got.iter().any(|o| swung(o, bob_id))).await;
    assert!(got.iter().any(|o| swung(o, bob_id)), "{got:?}");

    ann.attack(bob_id).await.unwrap();
    ann.use_entity(bob_id, InteractionHand::MainHand)
        .await
        .unwrap();
    let used = message("use Main player");
    let got = seen_until(&mut ann, |_, got| got.contains(&used)).await;
    assert!(got.contains(&message("attack player")), "{got:?}");
    assert!(got.contains(&used), "{got:?}");

    // What is not alive has no arm, and the client would end at a swing of it.
    ann.command("vis disguise Bob falling_block").await.unwrap();
    appears(&mut ann, "Bob", "falling_block").await;
    bob.swing().await.unwrap();
    appears_to_swing(&mut carl, bob_id).await;
    no_others_for(&mut ann, 600, |o| swung(o, bob_id)).await;

    ann.command("vis undisguise Bob").await.unwrap();
    appears(&mut ann, "Bob", "player").await;
    instance.shutdown().await;
}

async fn appears_to_swing(client: &mut TestClient, who: i32) {
    let got = others_until(client, |got| got.iter().any(|o| swung(o, who))).await;
    assert!(got.iter().any(|o| swung(o, who)), "{got:?}");
}

#[tokio::test]
async fn a_disguise_for_all_lasts_until_the_player_leaves_or_the_plugin_stops() {
    let dir = only("test:hide");
    let instance = plugins::start(&dir, SURVIVAL).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (bob, _) = join(&instance, "Bob").await;
    appears(&mut ann, "Bob", "player").await;

    ann.command("vis disguise-all Bob pig").await.unwrap();
    appears(&mut ann, "Bob", "pig").await;
    // A team names what is no player by its UUID.
    ann.command("vis glow Bob red").await.unwrap();
    let bob_uuid = offline_uuid("Bob").to_string();
    let teamed = |got: &[Other]| {
        got.iter().any(|o| {
            matches!(o, Other::Teamed(team)
                if matches!(&**team, Seen::Team { members, .. } if members == from_ref(&bob_uuid)))
        })
    };
    let got = others_until(&mut ann, teamed).await;
    assert!(teamed(&got), "{got:?}");
    let (mut carl, _) = join(&instance, "Carl").await;
    appears(&mut carl, "Bob", "pig").await;

    drop(bob);
    let gone = offline_uuid("Bob");
    let unlisted = |got: &[Other]| {
        got.iter()
            .any(|o| matches!(o, Other::Unlisted(ids) if ids.contains(&gone)))
    };
    let got = others_until(&mut ann, unlisted).await;
    assert!(unlisted(&got), "{got:?}");
    let (_bob, _) = join(&instance, "Bob").await;
    appears(&mut ann, "Bob", "player").await;

    ann.command("vis disguise-all Bob pig").await.unwrap();
    appears(&mut ann, "Bob", "pig").await;
    // Without its package, the next reload removes the plugin and its disguises.
    std::fs::remove_dir_all(&dir.path).unwrap();
    appears(&mut ann, "Bob", "player").await;
    instance.shutdown().await;
}
