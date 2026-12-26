//! Chat, building, game modes and player visibility in one session.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::building::{acked, assert_blocks, dig, joined, start, state, world};
use common::worlds::{join, seen};
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;
use orewyn::tools::testclient::{Other, Seen, TestClient};

async fn others(client: &mut TestClient) -> Vec<Other> {
    client.others_for(Duration::from_millis(800)).await.unwrap()
}

fn said(got: &[Seen], word: &str) -> bool {
    got.iter()
        .any(|s| matches!(s, Seen::Message(m) if m.contains(word)))
}

#[tokio::test]
async fn a_creative_player_breaks_a_block_while_another_watches_and_gets_chat() {
    let config =
        world("creative", 0.5, None) + "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\n";
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let got = others(&mut bob).await;
    let loaded = bob.wait_for_chunks(25, Duration::from_secs(30)).await;
    assert!(loaded.unwrap());
    assert!(
        got.iter()
            .any(|o| matches!(o, Other::Listed { name: Some(n), mode: Some(1), .. } if n == "Ann")),
        "{got:?}"
    );
    assert!(
        got.iter().any(|o| matches!(o, Other::Spawned { .. })),
        "{got:?}"
    );

    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [2, 62, 0], 1).await;
    ann.say("broke it").await.unwrap();
    assert_eq!(acked(&mut ann, 800).await, Some(1));
    let got = seen(&mut bob, 800).await;
    assert!(said(&got, "broke it"), "{got:?}");
    assert_blocks(&bob, &[([2, 62, 0], state("air"))]);

    // The command changes the one game mode that building and the tab list read.
    instance.command("gamemode adventure Ann");
    let got = others(&mut bob).await;
    assert!(
        got.iter()
            .any(|o| matches!(o, Other::Listed { mode: Some(2), .. })),
        "{got:?}"
    );
    seen(&mut ann, 300).await;
    dig(
        &mut ann,
        PlayerActionKind::StartDestroyBlock,
        [-2, 62, 0],
        2,
    )
    .await;
    assert_eq!(acked(&mut ann, 800).await, Some(2));
    seen(&mut bob, 500).await;
    assert_blocks(&bob, &[([-2, 62, 0], state("stone"))]);
    instance.shutdown().await;
}
