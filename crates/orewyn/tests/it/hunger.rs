//! Food as a client sees it with no plugin: nothing costs it and a meal feeds nothing
//! (issue #198).

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Fought, TestClient};

use crate::common;
use common::building::{joined, start, world};
use common::worlds::fought_until;

use crate::environment::watch;

/// A survival player on stone whose top is at y = 63.
async fn survivor() -> (Instance, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    watch(&mut ann, 200).await;
    (instance, ann)
}

fn changes_food(f: &Fought) -> bool {
    matches!(f, Fought::Food { food, .. } if *food != 20)
}

#[tokio::test]
async fn sprinting_takes_no_food_and_eating_feeds_nothing() {
    let (instance, mut ann) = survivor().await;
    ann.sprint(true).await.unwrap();
    // The move that costs the most exhaustion there is.
    ann.move_to(1000.5, 63.0, 0.5).await.unwrap();
    let got = watch(&mut ann, 2_000).await;
    assert!(!got.iter().any(changes_food), "{got:?}");

    instance.command("give Ann golden_apple");
    ann.sprint(false).await.unwrap();
    watch(&mut ann, 500).await;
    ann.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    let got = fought_until(&mut ann, |got| got.contains(&Fought::Consumed)).await;
    assert!(got.contains(&Fought::Consumed), "{got:?}");
    assert!(!got.iter().any(changes_food), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn letting_go_of_the_food_ends_the_meal() {
    let (instance, mut ann) = survivor().await;
    instance.command("give Ann golden_apple");
    watch(&mut ann, 500).await;
    ann.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    watch(&mut ann, 500).await;
    ann.release_use_item(2).await.unwrap();
    let got = watch(&mut ann, 2_000).await;
    assert!(!got.contains(&Fought::Consumed), "{got:?}");
    instance.shutdown().await;
}
