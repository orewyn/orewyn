//! Client events: a plugin sees each move and can cancel it, and pings a
//! client (milestone 0.0.12).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, seen};
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Seen, TestClient};

#[tokio::test]
async fn a_plugin_sees_moves_and_a_cancelled_one_sets_the_player_back() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:moves", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        ann.move_to(1.0, 64.0, 2.0).await.unwrap();
        assert_eq!(
            seen(&mut ann, 600).await,
            [Seen::Message("moved 1 64 2 ground true".into())]
        );
        ann.move_to(100.0, 64.0, 2.0).await.unwrap();
        let got = ann.next_seen(Duration::from_secs(1)).await.unwrap();
        let Some(Seen::Teleport { id, position, .. }) = got else {
            panic!("no setback: {got:?}");
        };
        assert_eq!(position, (1.0, 64.0, 2.0));
        // In flight when the setback was sent: it does not count.
        ann.move_to(3.0, 64.0, 2.0).await.unwrap();
        ann.confirm_teleport(id, position).await.unwrap();
        ann.move_to(4.0, 64.0, 2.0).await.unwrap();
        let after = seen(&mut ann, 600).await;
        assert!(
            after.contains(&Seen::Message("moved 4 64 2 ground true".into()))
                && !after.contains(&Seen::Message("moved 3 64 2 ground true".into())),
            "{after:?}"
        );
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_pong_is_an_event_that_is_ordered_after_earlier_moves() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:pings", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let got = ann.next_seen(Duration::from_secs(1)).await.unwrap();
        assert_eq!(got, Some(Seen::Ping(7)));
        ann.move_to(1.0, 64.0, 2.0).await.unwrap();
        ann.pong(7).await.unwrap();
        assert_eq!(
            seen(&mut ann, 600).await,
            [Seen::Message("pong 7 after a move true".into())]
        );
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_sends_a_payload_and_is_told_why_one_is_refused() {
    let instance = plugins::start(&only("test:payloads", ""), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = seen(&mut ann, 1000).await;
    assert!(
        got.contains(&Seen::Payload("acme:hello".into(), b"hi".to_vec())),
        "{got:?}"
    );
    let told: Vec<&Seen> = got
        .iter()
        .filter(|s| matches!(s, Seen::Message(_)))
        .collect();
    assert_eq!(told.len(), 2, "{got:?}");
    assert!(format!("{told:?}").contains("at most 32767 bytes, not 32768"));
    assert!(format!("{told:?}").contains("is not a `namespace:path`"));
    instance.shutdown().await;
}

/// Whether `test:moves` reads that the player uses an item, asked by a turn.
async fn uses(ann: &mut TestClient, yaw: f32) -> bool {
    tokio::time::sleep(Duration::from_millis(200)).await;
    ann.look(yaw, 0.0).await.unwrap();
    let told = format!("{:?}", seen(ann, 600).await);
    assert!(told.contains("has no physics"), "no answer: {told}");
    told.contains("has no physics using")
}

#[tokio::test]
async fn a_plugin_reads_that_a_player_uses_an_item_until_it_lets_go_or_switches() {
    let survival = TWO_WORLDS.replace("spectator", "survival");
    let instance = plugins::start(&only("test:moves", ""), &survival).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    // The hotbar slots 0 to 2, and arrows for the bow.
    for item in ["shield", "golden_apple", "bow", "arrow 8"] {
        instance.command(&format!("give Ann {item}"));
    }
    seen(&mut ann, 600).await;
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
            assert!(uses(&mut ann, yaw).await, "slot {slot}");
            if release {
                sequence += 1;
                ann.release_use_item(sequence).await.unwrap();
            } else {
                ann.select_slot(8).await.unwrap();
            }
            yaw += 10.0;
            assert!(!uses(&mut ann, yaw).await, "slot {slot}, release {release}");
        }
    }
    instance.shutdown().await;
}
