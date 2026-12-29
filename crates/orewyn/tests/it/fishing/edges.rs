//! The bobber at the world border and on a minecart (issue #2867).

use crate::common::clock::InGame;
use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, EntityDataValue};

use super::{bobber, pool, removed, use_rod};
use crate::common::building::{HOTBAR, item};
use crate::common::worlds::{entity_kind, others_until};

/// Where `seen` puts the entity, in the order told.
fn path(seen: &[Other], entity: i32) -> Vec<(f64, f64, f64)> {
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
    let got = bob
        .others_in(std::time::Duration::from_secs(3))
        .await
        .unwrap();
    let (id, _) = bobber(&got).unwrap();
    let way = path(&got, id);
    let furthest = way.iter().map(|p| p.0).fold(f64::MIN, f64::max);
    let last = way.last().unwrap().0;
    assert!(furthest < 5.0, "{way:?}");
    assert!(last < furthest - 0.2, "it did not come back: {way:?}");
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
    let kind = entity_kind("minecart");
    let cart_in = move |o: &[Other]| {
        o.iter().find_map(|o| match o {
            Other::Spawned { id, kind: k, .. } if *k == kind => Some(*id),
            _ => None,
        })
    };
    let got = others_until(&mut bob, |o| cart_in(o).is_some()).await;
    let cart = cart_in(&got).unwrap();

    use_rod(&mut ann, (-90.0, 15.0), 1).await;
    let hooked = |o: &[Other]| {
        o.iter().any(|o| {
            matches!(o, Other::Described { values, .. }
                if values.iter().any(|(i, v)| *i == 8
                    && matches!(v, EntityDataValue::Int { value } if value.0 == cart + 1)))
        })
    };
    let got = others_until(&mut bob, hooked).await;
    assert!(hooked(&got), "{got:?}");
    let (id, _) = bobber(&got).unwrap();

    use_rod(&mut ann, (-90.0, 15.0), 2).await;
    let pulled = |o: &[Other]| removed(o, id) && path(o, cart).iter().any(|p| p.0 < 4.4);
    let got = others_until(&mut bob, pulled).await;
    assert!(pulled(&got), "{got:?}");
    instance.shutdown().await;
}
