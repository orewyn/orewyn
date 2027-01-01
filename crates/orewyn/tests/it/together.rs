//! Chat, building, game modes and player visibility in one session.

use crate::common;
use crate::common::scene;

use std::time::Duration;

use common::building::{assert_blocks, dig, joined, passes, seen_until_ack, state, world};
use common::worlds::{join, others_until, seen_until, stays};
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;
use orewyn::tools::testclient::{Other, Seen};

fn said(got: &[Seen], word: &str) -> bool {
    got.iter()
        .any(|s| matches!(s, Seen::Message(m) if m.contains(word)))
}

#[tokio::test]
async fn a_creative_player_breaks_a_block_while_another_watches_and_gets_chat() {
    let config =
        world("creative", 0.5, None) + "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\n";
    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let listed =
        |o: &Other| matches!(o, Other::Listed { name: Some(n), mode: Some(1), .. } if n == "Ann");
    let spawned = |o: &Other| matches!(o, Other::Spawned { .. });
    let got = others_until(&mut bob, |got| {
        got.iter().any(listed) && got.iter().any(spawned)
    })
    .await;
    let loaded = bob.wait_for_chunks(25, Duration::from_secs(30)).await;
    assert!(loaded.unwrap());
    assert!(got.iter().any(listed), "{got:?}");
    assert!(got.iter().any(spawned), "{got:?}");

    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [2, 62, 0], 1).await;
    ann.say("broke it").await.unwrap();
    let got = seen_until_ack(&mut ann, 1).await;
    assert!(got.contains(&Seen::BlockAck(1)), "{got:?}");
    let got = seen_until(&mut bob, |_, got| said(got, "broke it")).await;
    assert!(said(&got, "broke it"), "{got:?}");
    passes(&mut bob, [2, 62, 0], "air").await;
    assert_blocks(&bob, &[([2, 62, 0], state("air"))]);

    // The scene changes the one game mode that building and the tab list read.
    scene::gamemode(&instance, "Ann", "adventure");
    let adventure = |o: &Other| matches!(o, Other::Listed { mode: Some(2), .. });
    let got = others_until(&mut bob, |got| got.iter().any(adventure)).await;
    assert!(got.iter().any(adventure), "{got:?}");
    seen_until(&mut ann, |_, got| got.contains(&Seen::GameMode(2))).await;
    dig(
        &mut ann,
        PlayerActionKind::StartDestroyBlock,
        [-2, 62, 0],
        2,
    )
    .await;
    let got = seen_until_ack(&mut ann, 2).await;
    assert!(got.contains(&Seen::BlockAck(2)), "{got:?}");
    let stone = state("stone");
    stays(&mut bob, 500, |bob| bob.block_at(-2, 62, 0) == stone).await;
    assert_blocks(&bob, &[([-2, 62, 0], stone)]);
    instance.shutdown().await;
}
