//! A client puts a minecart on a rail, sees it ride and breaks it, also over a restart.

use crate::common::clock::{InGame, hurry};
use std::time::Duration;

use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{HOTBAR, item, joined, place, start, world};
use crate::common::inventory::Player;
use crate::common::scene;
use crate::common::worlds::{no_others_for, others_until};

pub(crate) async fn others(client: &mut TestClient, ms: u64) -> Vec<Other> {
    client.others_in(Duration::from_millis(ms)).await.unwrap()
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

pub(super) fn appeared(o: &Other) -> bool {
    matches!(o, Other::Spawned { .. })
}

/// Hits `entity` until it is gone and what it leaves has appeared, and returns what the
/// client saw meanwhile. Each full hit adds 10, a tick takes 1 away, and more than 40 breaks it.
pub(crate) async fn hit_until_gone(client: &mut TestClient, entity: i32) -> Vec<Other> {
    let mut got = Vec::new();
    for _ in 0..20 {
        client.attack(entity).await.unwrap();
        got.extend(others(client, 300).await);
        if removed(&got, entity) {
            break;
        }
    }
    let left = !spawned(&got).is_empty();
    got.extend(others_until(client, |more| left || !spawned(more).is_empty()).await);
    got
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

/// Uses `entity` and waits for the screen that it opens.
pub(crate) async fn open(ann: &mut Player, entity: i32) {
    ann.client
        .use_entity(entity, InteractionHand::MainHand)
        .await
        .unwrap();
    ann.until(|p| p.open.is_some()).await;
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
async fn a_cart_starts_off_a_solid_block_without_the_redstone_plugin() {
    let mut config = world("creative", 0.5, None);
    config.push_str("[plugins.\"vanilla:redstone\"]\nenabled = false\n");
    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // No circuits run: the shapes are given and the powered rail is set powered.
    scene::block(&instance, [1, 63, 2], "stone");
    let rails = "rail[shape=east_west]";
    scene::fill(&instance, [3, 63, 2], [6, 63, 2], rails);
    let powered = "powered_rail[shape=east_west,powered=true]";
    scene::block(&instance, [2, 63, 2], powered);
    others(&mut ann, 500).await;
    use_cart(&mut ann, [2, 63, 2], 1).await;
    let far = |got: &[Other]| {
        let first = spawned(got).first().and_then(|s| last_at(got, s.0));
        first.is_some_and(|at| at.0 > 4.0)
    };
    let got = others_until(&mut ann, far).await;
    assert!(far(&got), "{got:?}");
}

#[tokio::test]
async fn a_powered_rail_sends_a_cart_down_the_track_and_hits_break_it() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    lay_track(&mut ann).await;
    use_cart(&mut ann, [2, 64, 2], 9).await;
    let far = |got: &[Other]| {
        let first = spawned(got).first().and_then(|s| last_at(got, s.0));
        first.is_some_and(|at| at.0 > 4.0)
    };
    let mut got = others_until(&mut ann, far).await;
    let [(id, from)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    // It rolls on until it rests.
    // A busy machine can stall the ticks, so one quiet window is not rest.
    let mut quiet = 0;
    while quiet < 4 {
        let more = others(&mut ann, 500).await;
        quiet = if last_at(&more, id).is_none() {
            quiet + 1
        } else {
            0
        };
        got.extend(more);
    }
    assert!((from.0 - 2.5).abs() < 0.2, "{from:?}");
    let at = last_at(&got, id).unwrap();
    assert!(at.0 > 4.0 && (at.2 - 2.5).abs() < 0.01, "{at:?}");

    // In survival a hit wobbles it, and enough of them break it into its item.
    instance.command("gamemode survival Ann");
    instance.command(&format!("tp Ann {} 63 0.5", at.0));
    others(&mut ann, 500).await;
    let got = hit_until_gone(&mut ann, id).await;
    assert!(
        got.iter()
            .any(|o| matches!(o, Other::Described { id: of, .. } if *of == id)),
        "{got:?}"
    );
    assert!(removed(&got, id), "{got:?}");
    let drops = spawned(&got);
    assert_eq!(drops.len(), 1, "{got:?}");
    no_others_for(&mut ann, 500, appeared).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cart_is_still_there_after_a_restart() {
    hurry();
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    place(&mut ann, "rail", [2, 62, 2], 1).await;
    others(&mut ann, 300).await;
    use_cart(&mut ann, [2, 63, 2], 2).await;
    let got = others_until(&mut ann, |got| !spawned(got).is_empty()).await;
    assert_eq!(spawned(&got).len(), 1, "{got:?}");
    no_others_for(&mut ann, 500, appeared).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let (mut ann, _) = crate::common::worlds::join(&instance, "Ann").await;
    let got = others_until(&mut ann, |got| !spawned(got).is_empty()).await;
    let [(id, at)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    no_others_for(&mut ann, 500, appeared).await;
    assert!(
        (at.0 - 2.5).abs() < 0.01 && (at.2 - 2.5).abs() < 0.01,
        "{at:?}"
    );
    // In creative one hit takes it, and it leaves no item.
    ann.attack(id).await.unwrap();
    let got = others_until(&mut ann, |got| removed(got, id)).await;
    assert!(removed(&got, id) && spawned(&got).is_empty(), "{got:?}");
    no_others_for(&mut ann, 500, appeared).await;
    instance.shutdown().await;
}

/// Sets a cart of `kind` on a rail at x = 2 and returns its entity ID.
pub(crate) async fn set_down(ann: &mut TestClient, kind: &str) -> i32 {
    place(ann, "rail", [2, 62, 2], 1).await;
    others(ann, 300).await;
    ann.set_creative_slot(HOTBAR, item(kind)).await.unwrap();
    ann.use_item_on([2, 63, 2], BlockFace::Up, 2).await.unwrap();
    let got = others_until(ann, |got| !spawned(got).is_empty()).await;
    let [(id, _)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    no_others_for(ann, 500, appeared).await;
    id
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
    let east = |got: &[Other]| last_at(got, id).is_some_and(|at| at.0 > 3.5);
    let got = others_until(&mut ann, east).await;
    // Ann stands west of the cart, so it drives east.
    let at = last_at(&got, id).unwrap();
    assert!(at.0 > 3.5, "{at:?}");
    instance.shutdown().await;
}
