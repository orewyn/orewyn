//! A client puts a minecart on a rail, sees it ride and breaks it, also over a restart.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, ContainerInput, InteractionHand,
};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{HOTBAR, item, joined, place, start, world};
use crate::common::inventory::{Player, some};

pub(crate) async fn others(client: &mut TestClient, ms: u64) -> Vec<Other> {
    client.others_for(Duration::from_millis(ms)).await.unwrap()
}

/// The entities that appeared: ID and position.
pub(crate) fn spawned(got: &[Other]) -> Vec<(i32, (f64, f64, f64))> {
    got.iter()
        .filter_map(|o| match o {
            Other::Spawned { id, position, .. } => Some((*id, *position)),
            _ => None,
        })
        .collect()
}

pub(crate) fn removed(got: &[Other], id: i32) -> bool {
    got.iter()
        .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&id)))
}

/// Where the entity was last told to be.
fn last_at(got: &[Other], entity: i32) -> Option<(f64, f64, f64)> {
    got.iter().rev().find_map(|o| match o {
        Other::Moved { id, position, .. } if *id == entity => Some(*position),
        _ => None,
    })
}

async fn use_cart(client: &mut TestClient, rail: [i32; 3], sequence: i32) {
    client
        .set_creative_slot(HOTBAR, item("minecart"))
        .await
        .unwrap();
    client
        .use_item_on(rail, BlockFace::Up, sequence)
        .await
        .unwrap();
}

/// A powered rail at x = 2, a redstone block under it and a stone behind it, and a rail after.
async fn lay_track(client: &mut TestClient) {
    place(client, "redstone_block", [2, 62, 2], 1).await;
    place(client, "stone", [1, 62, 2], 2).await;
    place(client, "stone", [1, 63, 2], 3).await;
    for (sequence, x) in (4..).zip(3..7) {
        place(client, "rail", [x, 62, 2], sequence).await;
    }
    place(client, "powered_rail", [2, 63, 2], 8).await;
    others(client, 500).await;
}

#[tokio::test]
async fn a_powered_rail_sends_a_cart_down_the_track_and_hits_break_it() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    lay_track(&mut ann).await;
    use_cart(&mut ann, [2, 64, 2], 9).await;
    let got = others(&mut ann, 3000).await;
    let [(id, from)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    assert!((from.0 - 2.5).abs() < 0.2, "{from:?}");
    let at = last_at(&got, id).unwrap();
    assert!(at.0 > 4.0 && (at.2 - 2.5).abs() < 0.01, "{at:?}");

    // In survival a hit wobbles it, and enough of them break it into its item.
    instance.command("gamemode survival Ann");
    instance.command(&format!("tp Ann {} 63 0.5", at.0));
    others(&mut ann, 500).await;
    let mut got = Vec::new();
    // Each full hit adds 10, a tick takes 1 away, and more than 40 breaks it.
    for _ in 0..20 {
        ann.attack(id).await.unwrap();
        got.extend(others(&mut ann, 300).await);
        if removed(&got, id) {
            break;
        }
    }
    got.extend(others(&mut ann, 500).await);
    assert!(
        got.iter()
            .any(|o| matches!(o, Other::Described { id: of, .. } if *of == id)),
        "{got:?}"
    );
    assert!(removed(&got, id), "{got:?}");
    let drops = spawned(&got);
    assert_eq!(drops.len(), 1, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cart_is_still_there_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    place(&mut ann, "rail", [2, 62, 2], 1).await;
    others(&mut ann, 300).await;
    use_cart(&mut ann, [2, 63, 2], 2).await;
    let got = others(&mut ann, 1000).await;
    assert_eq!(spawned(&got).len(), 1, "{got:?}");
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let (mut ann, _) = crate::common::worlds::join(&instance, "Ann").await;
    let got = others(&mut ann, 3000).await;
    let [(id, at)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    assert!(
        (at.0 - 2.5).abs() < 0.01 && (at.2 - 2.5).abs() < 0.01,
        "{at:?}"
    );
    // In creative one hit takes it, and it leaves no item.
    ann.attack(id).await.unwrap();
    let got = others(&mut ann, 1500).await;
    assert!(removed(&got, id) && spawned(&got).is_empty(), "{got:?}");
    instance.shutdown().await;
}

/// Sets a cart of `kind` on a rail at x = 2 and returns its entity ID.
pub(crate) async fn set_down(ann: &mut TestClient, kind: &str) -> i32 {
    place(ann, "rail", [2, 62, 2], 1).await;
    others(ann, 300).await;
    ann.set_creative_slot(HOTBAR, item(kind)).await.unwrap();
    ann.use_item_on([2, 63, 2], BlockFace::Up, 2).await.unwrap();
    let got = others(ann, 1000).await;
    let [(id, _)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    id
}

#[tokio::test]
async fn a_chest_cart_opens_keeps_what_is_put_in_and_drops_it_when_broken() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let id = set_down(&mut ann, "chest_minecart").await;
    ann.set_creative_slot(HOTBAR + 1, item("apple"))
        .await
        .unwrap();
    let mut ann = Player::new(ann);
    ann.client
        .use_entity(id, InteractionHand::MainHand)
        .await
        .unwrap();
    ann.until(|p| p.open.is_some()).await;
    assert_eq!(ann.screen().size, 63, "{:?}", ann.screen());
    // The second slot of the hotbar is slot 55 of this screen.
    ann.click(ann.window(), 55, 0, ContainerInput::QuickMove)
        .await;
    ann.until(|p| p.screen().at(0) == some("apple", 1)).await;
    ann.close().await;
    ann.client
        .use_entity(id, InteractionHand::MainHand)
        .await
        .unwrap();
    ann.until(|p| p.open.is_some()).await;
    assert_eq!(ann.screen().at(0), some("apple", 1));
    ann.close().await;

    ann.client.attack(id).await.unwrap();
    let got = others(&mut ann.client, 1500).await;
    // In creative the cart leaves no item, but what it held falls out.
    assert!(removed(&got, id), "{got:?}");
    assert_eq!(spawned(&got).len(), 1, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_furnace_cart_that_takes_coal_drives_away_from_the_player() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for (sequence, x) in (10..).zip(3..7) {
        place(&mut ann, "rail", [x, 62, 2], sequence).await;
    }
    let id = set_down(&mut ann, "furnace_minecart").await;
    ann.set_creative_slot(HOTBAR, item("coal")).await.unwrap();
    ann.use_entity(id, InteractionHand::MainHand).await.unwrap();
    let got = others(&mut ann, 2000).await;
    // Ann stands west of the cart, so it drives east.
    let at = last_at(&got, id).unwrap();
    assert!(at.0 > 3.5, "{at:?}");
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
    ann.client
        .use_entity(id, InteractionHand::MainHand)
        .await
        .unwrap();
    ann.until(|p| p.open.is_some()).await;
    ann.click(ann.window(), 55, 0, ContainerInput::QuickMove)
        .await;
    ann.until(|p| p.screen().at(0) == some("apple", 1)).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let (mut ann, _) = crate::common::worlds::join(&instance, "Ann").await;
    let got = others(&mut ann, 3000).await;
    let [(id, _)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    let mut ann = Player::new(ann);
    ann.client
        .use_entity(id, InteractionHand::MainHand)
        .await
        .unwrap();
    ann.until(|p| p.open.is_some()).await;
    assert_eq!(ann.screen().at(0), some("apple", 1));
    instance.shutdown().await;
}
