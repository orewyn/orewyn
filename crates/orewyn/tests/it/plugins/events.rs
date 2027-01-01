//! Client events: a plugin sees each move and can cancel it, and pings a
//! client (milestone 0.0.12).

use crate::common;
use crate::common::clock;
use crate::common::scene;

use common::building::until_holds;
use common::clients::only;
use common::plugins;
use common::worlds::{
    TWO_WORLDS, hears_only, join, message, next_seen, nothing_for, round_trip, seen_until,
};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Seen, TestClient};

#[tokio::test]
async fn a_plugin_sees_moves_and_a_cancelled_one_sets_the_player_back() {
    let instance = plugins::start(&scene::add(only("test:moves")), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.move_to(1.0, 64.0, 2.0).await.unwrap();
    hears_only(&mut ann, &message("moved 1 64 2 ground true")).await;
    ann.move_to(100.0, 64.0, 2.0).await.unwrap();
    let got = next_seen(&mut ann).await;
    let Seen::Teleport { id, position, .. } = got else {
        panic!("no setback: {got:?}");
    };
    assert_eq!(position, (1.0, 64.0, 2.0));
    // In flight when the setback was sent: it does not count.
    ann.move_to(3.0, 64.0, 2.0).await.unwrap();
    ann.confirm_teleport(id, position).await.unwrap();
    ann.move_to(4.0, 64.0, 2.0).await.unwrap();
    let last = message("moved 4 64 2 ground true");
    let after = seen_until(&mut ann, |_, got| got.contains(&last)).await;
    assert!(
        after.contains(&last) && !after.contains(&message("moved 3 64 2 ground true")),
        "{after:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_pong_is_an_event_that_is_ordered_after_earlier_moves() {
    let instance = plugins::start(&scene::add(only("test:pings")), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert_eq!(next_seen(&mut ann).await, Seen::Ping(7));
    ann.move_to(1.0, 64.0, 2.0).await.unwrap();
    ann.pong(7).await.unwrap();
    hears_only(&mut ann, &message("pong 7 after a move true")).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sends_a_payload_and_is_told_why_one_is_refused() {
    let instance = plugins::start(&scene::add(only("test:payloads")), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let hello = Seen::Payload("acme:hello".into(), b"hi".to_vec());
    let said = |s: &&Seen| matches!(s, Seen::Message(_));
    let got = seen_until(&mut ann, |_, got| {
        got.contains(&hello) && got.iter().filter(said).count() >= 2
    })
    .await;
    assert!(got.contains(&hello), "{got:?}");
    let told: Vec<&Seen> = got.iter().filter(said).collect();
    assert_eq!(told.len(), 2, "{got:?}");
    assert!(format!("{told:?}").contains("at most 32767 bytes, not 32768"));
    assert!(format!("{told:?}").contains("is not a `namespace:path`"));
    nothing_for(&mut ann, 800, |s| matches!(s, Seen::Message(_))).await;
    instance.shutdown().await;
}

/// Whether `test:moves` reads that the player uses an item, asked by a turn.
async fn uses(instance: &Instance, ann: &mut TestClient, yaw: f32) -> bool {
    // The instance has read what was sent, and a tick has published what the player does.
    round_trip(ann, "Ann").await;
    clock::ticks_pass(instance, 2).await;
    ann.look(yaw, 0.0).await.unwrap();
    let answered = |got: &[Seen]| format!("{got:?}").contains("has no physics");
    let told = seen_until(ann, |_, got| answered(got)).await;
    format!("{told:?}").contains("has no physics using")
}

#[tokio::test]
async fn a_plugin_reads_that_a_player_uses_an_item_until_it_lets_go_or_switches() {
    let survival = TWO_WORLDS.replace("spectator", "survival");
    let instance = plugins::start(&scene::add(only("test:moves")), &survival).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    // The hotbar slots 0 to 2, and arrows for the bow.
    for item in ["shield", "golden_apple", "bow", "arrow 8"] {
        scene::stack(&instance, "Ann", item);
    }
    until_holds(&mut ann, 39, "arrow").await;
    let (mut yaw, mut sequence) = (0.0, 0);
    for slot in 0..3 {
        ann.select_slot(slot).await.unwrap();
        // Uses the item, lets go, uses it again and switches away without a release.
        for release in [true, false] {
            sequence += 1;
            ann.use_item(InteractionHand::MainHand, (0.0, 0.0), sequence)
                .await
                .unwrap();
            yaw += 10.0;
            assert!(uses(&instance, &mut ann, yaw).await, "slot {slot}");
            if release {
                sequence += 1;
                ann.release_use_item(sequence).await.unwrap();
            } else {
                ann.select_slot(8).await.unwrap();
            }
            yaw += 10.0;
            assert!(
                !uses(&instance, &mut ann, yaw).await,
                "slot {slot}, release {release}"
            );
        }
    }
    instance.shutdown().await;
}
