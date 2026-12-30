//! A plugin click in a message: the plugin hears it, and a forged, repeated or
//! foreign click is dropped.

use crate::common;

use std::time::Duration;

use common::clients::only;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, nothing_for, seen};
use orewyn::protocol::Nbt;
use orewyn::tools::testclient::{Seen, TestClient};

async fn next(client: &mut TestClient) -> Seen {
    client
        .next_seen(Duration::from_secs(2))
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn a_plugin_hears_a_click_as_often_as_it_offered() {
    let instance = plugins::start(&only("test:button"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert_eq!(
        next(&mut ann).await,
        Seen::Message("<custom orewyn:message>[Accept]".into())
    );
    let click = ann.message_click().unwrap();
    for _ in 0..2 {
        ann.send_packet(&click).await.unwrap();
        assert_eq!(next(&mut ann).await, Seen::Message("click 4 duel".into()));
    }
    ann.send_packet(&click).await.unwrap();
    nothing_for(&mut ann, 500, |_| true).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_click_that_was_not_offered_to_the_player_is_dropped() {
    let instance = plugins::start(&only("test:button"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    next(&mut ann).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    next(&mut bob).await;
    seen(&mut ann, 500).await;
    // Bob's own offer has the first number of its connection; a number that
    // Bob was never sent does nothing.
    let mut forged = bob.message_click().unwrap();
    if let Some(Nbt::Compound(payload)) = &mut forged.payload.0.0 {
        payload.insert("orewyn:token", Nbt::Long(1_000));
    }
    bob.send_packet(&forged).await.unwrap();
    nothing_for(&mut bob, 500, |_| true).await;
    nothing_for(&mut ann, 100, |_| true).await;
    instance.shutdown().await;
}
