//! Interaction and payload events: a plugin sees swings, digs, uses, the
//! held slot and custom payloads, and can cancel a dig or a use of a block
//! (milestone 0.0.12, track B).

use crate::common;

use common::building::seen_until_ack;
use common::clients::only;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, nothing_for, seen_until};
use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, InteractionHand, PlayerActionKind,
};

fn message(text: &str) -> Seen {
    Seen::Message(text.into())
}

#[tokio::test]
async fn a_plugin_sees_what_the_client_does_in_packet_order() {
    let instance = plugins::start(&only("test:hands"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.swing().await.unwrap();
    ann.select_slot(4).await.unwrap();
    // No slot of the hotbar: no event.
    ann.select_slot(9).await.unwrap();
    ann.use_item(InteractionHand::OffHand, (90.0, -10.0), 1)
        .await
        .unwrap();
    ann.custom_payload("acme:hello", b"hi").await.unwrap();
    ann.dig(
        PlayerActionKind::StartDestroyBlock,
        [1, 63, 2],
        BlockFace::Up,
        2,
    )
    .await
    .unwrap();
    // Dropping an item is the same packet and no dig.
    ann.dig(PlayerActionKind::DropItem, [0, 0, 0], BlockFace::Down, 0)
        .await
        .unwrap();
    ann.use_item_on([-3, 64, 5], BlockFace::North, 3)
        .await
        .unwrap();
    let all = |got: &[Seen]| {
        let said = got.iter().filter(|s| matches!(s, Seen::Message(_)));
        got.contains(&Seen::BlockAck(3)) && said.count() >= 6
    };
    let got = seen_until(&mut ann, |_, got| all(got)).await;
    nothing_for(&mut ann, 800, |_| true).await;
    let (acks, said): (Vec<_>, Vec<_>) = got
        .into_iter()
        .partition(|s| matches!(s, Seen::BlockAck(_)));
    // As vanilla: the highest sequence of each tick.
    assert_eq!(acks.last(), Some(&Seen::BlockAck(3)));
    // Events of one type come in one batch, so the plugin may hear types
    // in another order; `seq` still follows the packets.
    let mut said: Vec<String> = said
        .into_iter()
        .map(|s| match s {
            Seen::Message(t) => t.replace(" out of order", ""),
            other => format!("{other:?}"),
        })
        .collect();
    said.sort();
    assert_eq!(
        said,
        [
            "acme:hello hi",
            "dig DigStage::Start 1 63 2 BlockFace::Up",
            "slot 4",
            "swing",
            "use Hand::Off looking 90 -10",
            "use on -3 64 5 BlockFace::North Hand::Main at 0.5 1 0.5",
        ]
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cancelled_dig_or_use_is_acknowledged_and_nothing_reacts() {
    let instance = plugins::start(&only("test:hands"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.dig(
        PlayerActionKind::StopDestroyBlock,
        [100, 63, 2],
        BlockFace::Up,
        7,
    )
    .await
    .unwrap();
    ann.use_item_on([100, 63, 2], BlockFace::Up, 8)
        .await
        .unwrap();
    // The true blocks come back, then the acknowledgement; nothing else.
    let got = seen_until_ack(&mut ann, 8).await;
    assert!(
        got.iter().all(|s| matches!(s, Seen::BlockAck(7 | 8))),
        "{got:?}"
    );
    assert_eq!(got.last(), Some(&Seen::BlockAck(8)));
    nothing_for(&mut ann, 600, |_| true).await;
    ann.dig(
        PlayerActionKind::AbortDestroyBlock,
        [2, 63, 2],
        BlockFace::East,
        9,
    )
    .await
    .unwrap();
    let want = [
        message("dig DigStage::Abort 2 63 2 BlockFace::East"),
        Seen::BlockAck(9),
    ];
    let got = seen_until(&mut ann, |_, got| want.iter().all(|w| got.contains(w))).await;
    assert_eq!(got, want);
    nothing_for(&mut ann, 600, |_| true).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_action_that_no_plugin_watches_is_only_acknowledged() {
    let instance = plugins::start(&only("test:moves"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.swing().await.unwrap();
    ann.custom_payload("acme:hello", b"hi").await.unwrap();
    ann.use_item_on([1, 63, 2], BlockFace::Up, 4).await.unwrap();
    assert_eq!(seen_until_ack(&mut ann, 4).await, [Seen::BlockAck(4)]);
    nothing_for(&mut ann, 600, |_| true).await;
    instance.shutdown().await;
}
