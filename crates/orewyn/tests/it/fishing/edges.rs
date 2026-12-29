//! The bobber at the world border and on what is neither alive nor an item (issues #2867
//! and #3063).

use crate::common::clock::InGame;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, EntityDataValue, InteractionHand,
};
use orewyn::tools::testclient::{Other, TestClient};

use super::{bobber, pool, removed, use_rod};
use crate::common::building::{HOTBAR, item};
use crate::common::worlds::{entity_kind, no_others_for, others_until};

/// Where `seen` puts the entity, in the order told.
pub(super) fn path(seen: &[Other], entity: i32) -> Vec<(f64, f64, f64)> {
    seen.iter()
        .filter_map(|o| match o {
            Other::Spawned { id, position, .. } | Other::Moved { id, position, .. }
                if *id == entity =>
            {
                Some(*position)
            }
            _ => None,
        })
        .collect()
}

/// Whether `seen` holds a bobber that hangs on the entity.
pub(super) fn hangs_on(seen: &[Other], entity: i32) -> bool {
    seen.iter().any(|o| {
        matches!(o, Other::Described { values, .. }
            if values.iter().any(|(i, v)| *i == 8
                && matches!(v, EntityDataValue::Int { value } if value.0 == entity + 1)))
    })
}

/// The entity ID of the spawned entity of the kind `name`, once `client` sees it.
pub(super) async fn spawn_of(client: &mut TestClient, name: &str) -> i32 {
    let kind = entity_kind(name);
    let found = |o: &[Other]| {
        o.iter().find_map(|o| match o {
            Other::Spawned { id, kind: k, .. } if *k == kind => Some(*id),
            _ => None,
        })
    };
    let got = others_until(client, |o| found(o).is_some()).await;
    found(&got).unwrap()
}

/// Whether the bobber of `seen` has turned back from the furthest east that it got.
fn came_back(seen: &[Other]) -> bool {
    let Some((id, _)) = bobber(seen) else {
        return false;
    };
    let way = path(seen, id);
    let furthest = way.iter().map(|p| p.0).fold(f64::MIN, f64::max);
    way.last().is_some_and(|p| p.0 < furthest - 0.2)
}

#[tokio::test]
async fn the_world_border_bounces_the_bobber() {
    let (instance, mut ann, mut bob) = pool().await;
    bob.move_to(0.5, 63.0, 3.5).await.unwrap();
    // The east edge is at x = 5.
    instance.command("worldborder center 0.0 0.0");
    instance.command("worldborder set 10");
    bob.others_in(std::time::Duration::from_millis(300))
        .await
        .unwrap();
    use_rod(&mut ann, (-90.0, -20.0), 1).await;
    let got = others_until(&mut bob, came_back).await;
    assert!(came_back(&got), "it did not come back: {got:?}");
    let (id, _) = bobber(&got).unwrap();
    let way = path(&got, id);
    assert!(way.iter().all(|p| p.0 < 5.0), "{way:?}");
    // It stays inside while it falls.
    no_others_for(&mut bob, 2_000, |o| {
        path(std::slice::from_ref(o), id).iter().any(|p| p.0 >= 5.0)
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bobber_hangs_on_a_minecart_and_pulls_it() {
    let (instance, mut ann, mut bob) = pool().await;
    // Bob puts it on a rail that stands on a pillar in the pool.
    instance.command("setblock 4 62 0 stone");
    instance.command("setblock 4 63 0 rail[shape=east_west]");
    instance.command("gamemode creative Bob");
    bob.move_to(4.5, 63.0, 3.5).await.unwrap();
    bob.set_creative_slot(HOTBAR, item("minecart"))
        .await
        .unwrap();
    bob.use_item_on([4, 63, 0], BlockFace::Up, 1).await.unwrap();
    let cart = spawn_of(&mut bob, "minecart").await;

    use_rod(&mut ann, (-90.0, 15.0), 1).await;
    let got = others_until(&mut bob, |o| hangs_on(o, cart)).await;
    assert!(hangs_on(&got, cart), "{got:?}");
    let (id, _) = bobber(&got).unwrap();

    use_rod(&mut ann, (-90.0, 15.0), 2).await;
    let pulled = |o: &[Other]| removed(o, id) && path(o, cart).iter().any(|p| p.0 < 4.4);
    let got = others_until(&mut bob, pulled).await;
    assert!(pulled(&got), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bobber_hangs_on_a_boat_and_pulls_it() {
    let (instance, mut ann, mut bob) = pool().await;
    // Bob puts it on the water, looking north and down.
    instance.command("gamemode creative Bob");
    bob.move_to(4.5, 63.0, 3.5).await.unwrap();
    bob.set_creative_slot(HOTBAR, item("oak_boat"))
        .await
        .unwrap();
    bob.use_item(InteractionHand::MainHand, (180.0, 30.0), 1)
        .await
        .unwrap();
    let boat = spawn_of(&mut bob, "oak_boat").await;

    use_rod(&mut ann, (-90.0, 15.0), 1).await;
    let got = others_until(&mut bob, |o| hangs_on(o, boat)).await;
    assert!(hangs_on(&got, boat), "{got:?}");
    let (id, _) = bobber(&got).unwrap();

    use_rod(&mut ann, (-90.0, 15.0), 2).await;
    let pulled = |o: &[Other]| removed(o, id) && path(o, boat).iter().any(|p| p.0 < 4.3);
    let got = others_until(&mut bob, pulled).await;
    assert!(pulled(&got), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bobber_hangs_on_an_end_crystal_and_leaves_it_whole() {
    let (instance, mut ann, mut bob) = pool().await;
    instance.command("setblock 4 63 0 obsidian");
    instance.command("gamemode creative Bob");
    bob.move_to(4.5, 63.0, 3.5).await.unwrap();
    bob.set_creative_slot(HOTBAR, item("end_crystal"))
        .await
        .unwrap();
    bob.use_item_on([4, 63, 0], BlockFace::Up, 1).await.unwrap();
    let crystal = spawn_of(&mut bob, "end_crystal").await;

    use_rod(&mut ann, (-90.0, 0.0), 1).await;
    let got = others_until(&mut bob, |o| hangs_on(o, crystal)).await;
    assert!(hangs_on(&got, crystal), "{got:?}");
    let (id, _) = bobber(&got).unwrap();

    use_rod(&mut ann, (-90.0, 0.0), 2).await;
    let got = others_until(&mut bob, |o| removed(o, id)).await;
    assert!(removed(&got, id), "{got:?}");
    assert!(!removed(&got, crystal), "{got:?}");
    instance.shutdown().await;
}
