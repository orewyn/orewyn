//! `orewyn:player/attack` and `interact-entity` on entities: plugins hear what is hit or
//! used and refuse it (issue #959).

use crate::common::answers::seen_until;
use crate::common::scene;
use crate::common::worlds::no_others_for;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common::building::{HOTBAR, item, joined, seen_until_ack, start_plugins, world};
use crate::common::clients::only;
use crate::common::plugins;
use crate::common::worlds::{nothing_for, others_until};
use crate::minecarts::spawned;

fn messages(got: &[Seen]) -> Vec<String> {
    got.iter()
        .filter_map(|s| match s {
            Seen::Message(m) => Some(m.clone()),
            _ => None,
        })
        .collect()
}

/// Expects that what `ann` did is said once, as `line`.
async fn said(ann: &mut TestClient, line: &str) {
    let got = seen_until(ann, |got| !messages(got).is_empty()).await;
    nothing_for(ann, 700, |s| matches!(s, Seen::Message(_))).await;
    assert_eq!(messages(&got), [line]);
}

/// The one entity that appears now.
async fn appears(ann: &mut TestClient) -> i32 {
    let got = others_until(ann, |got| !spawned(got).is_empty()).await;
    no_others_for(ann, 700, |o| matches!(o, Other::Spawned { .. })).await;
    let [(id, _)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    id
}

/// The directory of the plugins must live as long as the instance.
async fn flat(on: &str) -> (plugins::Dir, Instance, TestClient) {
    let dir = only(on);
    let instance = start_plugins(&scene::add(dir.clone()), &world("creative", 0.5, None)).await;
    let ann = joined(&instance, "Ann").await;
    (dir, instance, ann)
}

/// Uses `what` on the floor block at `x`, and returns the entity that appears.
async fn put(ann: &mut TestClient, what: &str, x: i32, sequence: i32) -> i32 {
    ann.set_creative_slot(HOTBAR, item(what)).await.unwrap();
    ann.use_item_on([x, 62, 2], BlockFace::Up, sequence)
        .await
        .unwrap();
    appears(ann).await
}

#[tokio::test]
async fn a_plugin_hears_what_is_hit_and_used() {
    let (_dir, instance, mut ann) = flat("test:hits").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    let stand = put(&mut ann, "armor_stand", 0, 1).await;
    let frame = put(&mut ann, "item_frame", 1, 2).await;
    ann.command("hits spawn").await.unwrap();
    let got = others_until(&mut ann, |got| spawned(got).len() >= 2).await;
    no_others_for(&mut ann, 700, |o| matches!(o, Other::Spawned { .. })).await;
    let found = spawned(&got);
    assert_eq!(found.len(), 2, "{got:?}");
    // The interaction entity stands at negative x, the NPC at positive x.
    let plugin = found.iter().find(|(_, at)| at.0 < 0.0).unwrap().0;
    let npc = found.iter().find(|(_, at)| at.0 > 0.0).unwrap().0;
    for (id, name) in [
        (stand, "armor_stand \"\" 0 0.5x1.975"),
        // It lies on the floor, so it is as high as it is thick.
        (frame, "item_frame \"\" 0 0.75x0.0625"),
        (plugin, "interaction \"test:hits\" 1 1x1"),
        (npc, "player \"test:hits\" 2 0.6x1.8"),
    ] {
        // The use comes first: a hit breaks an empty frame.
        ann.use_entity(id, InteractionHand::OffHand).await.unwrap();
        said(&mut ann, &format!("use Off {name}")).await;
        ann.attack(id).await.unwrap();
        said(&mut ann, &format!("attack {name}")).await;
    }
    // A use opens the chest of a cart, so one is only hit, and last.
    ann.set_creative_slot(HOTBAR, item("rail")).await.unwrap();
    ann.use_item_on([2, 62, 2], BlockFace::Up, 3).await.unwrap();
    seen_until_ack(&mut ann, 3).await;
    let cart = put_cart(&mut ann).await;
    ann.attack(cart).await.unwrap();
    said(&mut ann, "attack chest_minecart \"\" 0 0.98x0.7").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_cancels_a_hit_and_a_use_of_an_entity() {
    let (_dir, instance, mut ann) = flat("test:pacifist").await;
    ann.set_creative_slot(HOTBAR, item("rail")).await.unwrap();
    ann.use_item_on([2, 62, 2], BlockFace::Up, 1).await.unwrap();
    seen_until_ack(&mut ann, 1).await;
    let cart = put_cart(&mut ann).await;
    // In creative one hit would take the cart, and a use would open its chest.
    ann.attack(cart).await.unwrap();
    let gone = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&cart));
    no_others_for(&mut ann, 700, gone).await;
    ann.use_entity(cart, InteractionHand::MainHand)
        .await
        .unwrap();
    nothing_for(&mut ann, 700, |s| matches!(s, Seen::ScreenOpened(..))).await;
    instance.shutdown().await;
}

/// Sets a chest minecart on the rail and returns its entity ID.
async fn put_cart(ann: &mut TestClient) -> i32 {
    ann.set_creative_slot(HOTBAR, item("chest_minecart"))
        .await
        .unwrap();
    ann.use_item_on([2, 63, 2], BlockFace::Up, 2).await.unwrap();
    appears(ann).await
}
