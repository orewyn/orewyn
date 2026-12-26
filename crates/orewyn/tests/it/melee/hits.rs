//! `orewyn:player/attack` and `interact-entity` on entities: plugins hear what is hit or
//! used and refuse it (issue #959).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common::building::{HOTBAR, item, joined, providers, world};
use crate::common::clients::only;
use crate::common::plugins;
use crate::common::worlds::seen;
use crate::minecarts::{others, removed, spawned};

/// Instance, world and region scope, in the world of `building::world`.
const SCOPES: [&str; 3] = ["", "scope = \"world\"", "scope = \"region\""];

async fn said(ann: &mut TestClient) -> Vec<String> {
    let got = seen(ann, 700).await;
    got.into_iter()
        .filter_map(|s| match s {
            Seen::Message(m) => Some(m),
            _ => None,
        })
        .collect()
}

/// The directory of the plugins must live as long as the instance.
async fn flat(on: &str, scope: &str) -> (plugins::Dir, Instance, TestClient) {
    let dir = only(on, scope);
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts");
    let ann = joined(&instance, "Ann").await;
    (dir, instance, ann)
}

/// Uses `what` on the floor block at `x`, and returns the entity that appears.
async fn put(ann: &mut TestClient, what: &str, x: i32, sequence: i32) -> i32 {
    ann.set_creative_slot(HOTBAR, item(what)).await.unwrap();
    ann.use_item_on([x, 62, 2], BlockFace::Up, sequence)
        .await
        .unwrap();
    let got = others(ann, 700).await;
    let [(id, _)] = spawned(&got)[..] else {
        panic!("{what}: {got:?}");
    };
    id
}

#[tokio::test]
async fn a_plugin_hears_what_is_hit_and_used() {
    for scope in SCOPES {
        let (_dir, instance, mut ann) = flat("test:hits", scope).await;
        ann.move_to(0.5, 63.0, 0.5).await.unwrap();
        others(&mut ann, 300).await;
        let stand = put(&mut ann, "armor_stand", 0, 1).await;
        let frame = put(&mut ann, "item_frame", 1, 2).await;
        ann.command("hits spawn").await.unwrap();
        let got = others(&mut ann, 1000).await;
        let found = spawned(&got);
        assert_eq!(found.len(), 2, "{scope}: {got:?}");
        // The interaction entity stands at negative x, the NPC at positive x.
        let plugin = found.iter().find(|(_, at)| at.0 < 0.0).unwrap().0;
        let npc = found.iter().find(|(_, at)| at.0 > 0.0).unwrap().0;
        said(&mut ann).await;
        for (id, name) in [
            (stand, "armor_stand \"\" 0 0.5x1.975"),
            // It lies on the floor, so it is as high as it is thick.
            (frame, "item_frame \"\" 0 0.75x0.0625"),
            (plugin, "interaction \"test:hits\" 1 1x1"),
            (npc, "player \"test:hits\" 2 0.6x1.8"),
        ] {
            // The use comes first: a hit breaks an empty frame.
            ann.use_entity(id, InteractionHand::OffHand).await.unwrap();
            assert_eq!(said(&mut ann).await, [format!("use Off {name}")], "{scope}");
            ann.attack(id).await.unwrap();
            assert_eq!(said(&mut ann).await, [format!("attack {name}")], "{scope}");
        }
        // A use opens the chest of a cart, so one is only hit, and last.
        ann.set_creative_slot(HOTBAR, item("rail")).await.unwrap();
        ann.use_item_on([2, 62, 2], BlockFace::Up, 3).await.unwrap();
        others(&mut ann, 300).await;
        let cart = put_cart(&mut ann).await;
        said(&mut ann).await;
        ann.attack(cart).await.unwrap();
        assert_eq!(
            said(&mut ann).await,
            ["attack chest_minecart \"\" 0 0.98x0.7"],
            "{scope}"
        );
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_cancels_a_hit_and_a_use_of_an_entity() {
    for scope in SCOPES {
        let (_dir, instance, mut ann) = flat("test:pacifist", scope).await;
        ann.set_creative_slot(HOTBAR, item("rail")).await.unwrap();
        ann.use_item_on([2, 62, 2], BlockFace::Up, 1).await.unwrap();
        others(&mut ann, 300).await;
        let cart = put_cart(&mut ann).await;
        // In creative one hit would take the cart, and a use would open its chest.
        ann.attack(cart).await.unwrap();
        assert!(!removed(&others(&mut ann, 700).await, cart), "{scope}");
        ann.use_entity(cart, InteractionHand::MainHand)
            .await
            .unwrap();
        let got = seen(&mut ann, 700).await;
        assert!(
            !got.iter().any(|s| matches!(s, Seen::ScreenOpened { .. })),
            "{scope}: {got:?}"
        );
        instance.shutdown().await;
    }
}

/// Sets a chest minecart on the rail and returns its entity ID.
async fn put_cart(ann: &mut TestClient) -> i32 {
    ann.set_creative_slot(HOTBAR, item("chest_minecart"))
        .await
        .unwrap();
    ann.use_item_on([2, 63, 2], BlockFace::Up, 2).await.unwrap();
    let got = others(ann, 700).await;
    let [(id, _)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    id
}
