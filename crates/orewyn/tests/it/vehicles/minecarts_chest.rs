//! A client fills a chest minecart, and it keeps its items until it is broken.

use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::minecarts::{appeared, open, removed, set_down, spawned};
use crate::common::building::{HOTBAR, item, joined, start, world};
use crate::common::inventory::{Player, some};
use crate::common::worlds::{no_others_for, others_until};

#[tokio::test]
async fn a_chest_cart_opens_keeps_what_is_put_in_and_drops_it_when_broken() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let id = set_down(&mut ann, "chest_minecart").await;
    ann.set_creative_slot(HOTBAR + 1, item("apple"))
        .await
        .unwrap();
    let mut ann = Player::new(ann);
    open(&mut ann, id).await;
    assert_eq!(ann.screen().size, 63, "{:?}", ann.screen());
    // The second slot of the hotbar is slot 55 of this screen.
    ann.click(ann.window(), 55, 0, ContainerInput::QuickMove)
        .await;
    ann.until(|p| p.screen().at(0) == some("apple", 1)).await;
    ann.close().await;
    open(&mut ann, id).await;
    assert_eq!(ann.screen().at(0), some("apple", 1));
    ann.close().await;

    ann.client.attack(id).await.unwrap();
    let got = others_until(&mut ann.client, |got| {
        removed(got, id) && !spawned(got).is_empty()
    })
    .await;
    // In creative the cart leaves no item, but what it held falls out.
    assert!(removed(&got, id), "{got:?}");
    assert_eq!(spawned(&got).len(), 1, "{got:?}");
    no_others_for(&mut ann.client, 500, appeared).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_chest_cart_keeps_its_items_over_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let id = set_down(&mut ann, "chest_minecart").await;
    ann.set_creative_slot(HOTBAR + 1, item("apple"))
        .await
        .unwrap();
    let mut ann = Player::new(ann);
    open(&mut ann, id).await;
    ann.click(ann.window(), 55, 0, ContainerInput::QuickMove)
        .await;
    ann.until(|p| p.screen().at(0) == some("apple", 1)).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let (mut ann, _) = crate::common::worlds::join(&instance, "Ann").await;
    let got = others_until(&mut ann, |got| !spawned(got).is_empty()).await;
    let [(id, _)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    no_others_for(&mut ann, 500, appeared).await;
    let mut ann = Player::new(ann);
    open(&mut ann, id).await;
    assert_eq!(ann.screen().at(0), some("apple", 1));
    instance.shutdown().await;
}
