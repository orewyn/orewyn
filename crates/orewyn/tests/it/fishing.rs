//! A player casts a fishing rod, and the bobber hangs on what it meets (issue #1057).

use crate::common::clock::InGame;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{EntityDataValue, InteractionHand};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::enchanted_tools::{ann, equip};
use common::building::{joined, world};
use common::inventory::Player;
use common::worlds::{entity_kind, others_until};

mod edges;
mod flying;
mod scenery;

/// The hotbar slot that the rod goes into.
const HAND: i16 = 36;
/// Looks east and a little down, into the pool.
const EAST: (f32, f32) = (-90.0, 20.0);
/// Lure in the enchantment registry, at level 3.
const LURE: (i32, i32) = (22, 3);

/// Ann at the west end of a pool with a rod in hand, and Bob who watches.
async fn pool() -> (Instance, Player, TestClient) {
    pool_on(scene::start(&world("survival", 0.5, None), "stone").await).await
}

/// The same pool on a running instance.
pub(crate) async fn pool_on(instance: Instance) -> (Instance, Player, TestClient) {
    let mut ann = ann(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(0.5, 63.0, 6.5).await.unwrap();
    instance.command("fill 2 60 -3 9 62 3 water");
    equip(&instance, &mut ann, HAND, "fishing_rod", LURE, 0).await;
    (instance, ann, bob)
}

pub(crate) async fn use_rod(ann: &mut Player, look: (f32, f32), sequence: i32) {
    ann.client
        .use_item(InteractionHand::MainHand, look, sequence)
        .await
        .unwrap();
}

/// The bobber that `seen` holds: its entity ID and the data of its spawn.
fn bobber(seen: &[Other]) -> Option<(i32, i32)> {
    let kind = entity_kind("fishing_bobber");
    seen.iter().find_map(|o| match o {
        Other::Spawned {
            id, data, kind: k, ..
        } if *k == kind => Some((*id, *data)),
        _ => None,
    })
}

fn removed(seen: &[Other], id: i32) -> bool {
    seen.iter()
        .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&id)))
}

#[tokio::test]
async fn a_bobber_hangs_on_a_player_and_pulls_them() {
    let (instance, mut ann, mut bob) = pool().await;
    bob.move_to(4.5, 63.0, 0.5).await.unwrap();
    bob.others_in(Duration::from_millis(300)).await.unwrap();
    use_rod(&mut ann, (-90.0, 0.0), 1).await;
    let hooked = |o: &[Other]| {
        o.iter().any(|o| {
            matches!(o, Other::Described { values, .. }
                if values.iter().any(|(i, v)| *i == 8
                    && matches!(v, EntityDataValue::Int { value } if value.0 > 0)))
        })
    };
    let got = others_until(&mut bob, hooked).await;
    assert!(hooked(&got), "{got:?}");
    let (id, _) = bobber(&got).unwrap();

    use_rod(&mut ann, (-90.0, 0.0), 2).await;
    let pulled = |o: &[Other]| {
        o.iter()
            .any(|o| matches!(o, Other::Signalled(of, 31) if *of == id))
    };
    let got = others_until(&mut bob, |o| pulled(o) && removed(o, id)).await;
    assert!(pulled(&got), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_bobber_goes_when_the_rod_leaves_the_hand() {
    let (instance, mut ann, mut bob) = pool().await;
    use_rod(&mut ann, EAST, 1).await;
    let cast = others_until(&mut bob, |o| bobber(o).is_some()).await;
    let (id, _) = bobber(&cast).unwrap();
    instance.command("clear Ann");
    let gone = others_until(&mut bob, |o| removed(o, id)).await;
    assert!(removed(&gone, id), "{gone:?}");
    instance.shutdown().await;
}
