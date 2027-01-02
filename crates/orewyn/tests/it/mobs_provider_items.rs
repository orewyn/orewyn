//! The items of a plugin's mobs (`test:herd`): a client sees a goat spawn with the gear of its
//! rules, take a loose item, hold it and throw it, and answer a click with an item.

mod allay;
mod gestures;
mod golem;

use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{InteractionHand, PlayerActionKind};
use orewyn::tools::testclient::{Other, Screen, Seen, TestClient};

use crate::common;
use common::building::{dig, item};
use common::mobs::dropped;
use common::plugins;
use common::worlds::{entity_kind, join, nothing_for, others_until};

/// The equipment slots of a client.
const MAIN_HAND: u8 = 0;
const HEAD: u8 = 5;
/// The window slot of the item that Ann holds.
const HELD: usize = 36;

async fn world() -> (Instance, TestClient) {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
    ]));
    let config = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
                  game-mode = \"survival\"\ngenerator = \"test:flat\"\n\
                  physics = \"vanilla:physics\"\nmobs = \"test:herd\"\nspawn = [0.5, 63.0, 0.5]\n";
    let instance = plugins::start(&dir, config).await;
    let (ann, _) = join(&instance, "Ann").await;
    (instance, ann)
}

/// The ID of the first goat that appeared.
fn goat(seen: &[Other]) -> Option<i32> {
    let wanted = entity_kind("goat");
    seen.iter().find_map(|o| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    })
}

/// What `seen` says last that the entity has in `slot`.
#[allow(
    clippy::option_option,
    reason = "the outer one is for a slot not told of yet, the inner one for an empty slot"
)]
fn worn(seen: &[Other], entity: i32, slot: u8) -> Option<Option<i32>> {
    seen.iter().rev().find_map(|o| match o {
        Other::Equipped { id, slots } if *id == entity => {
            slots.iter().find(|(s, _)| *s == slot).map(|(_, i)| *i)
        }
        _ => None,
    })
}

/// Reads on until the window of Ann holds what `done` wants.
async fn window(ann: &mut TestClient, done: impl Fn(&Screen) -> bool) {
    let deadline = clock::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    loop {
        let last = seen.iter().rev().find_map(|e| match e {
            Seen::Screen(s) if s.window == 0 => Some(s),
            _ => None,
        });
        if last.is_some_and(&done) {
            return;
        }
        assert!(clock::now() < deadline, "{seen:#?}");
        seen.extend(ann.seen_in(Duration::from_millis(100)).await.unwrap());
    }
}

/// Whether the hand of Ann holds `count` of the item.
fn holds(screen: &Screen, name: &str, count: i32) -> bool {
    screen
        .at(HELD)
        .is_some_and(|s| s.item == item(name) && s.count == count)
}

#[tokio::test]
async fn a_goat_summoned_without_data_wears_the_gear_of_its_rules() {
    let (instance, mut ann) = world().await;
    scene::summon(&instance, "goat", [1.5, 63.0, 0.5], "");

    let helmet = Some(Some(item("iron_helmet")));
    others_until(&mut ann, |got| {
        goat(got).is_some_and(|g| worn(got, g, HEAD) == helmet)
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_goat_takes_an_emerald_holds_it_and_throws_it() {
    let (instance, mut ann) = world().await;
    scene::give(&instance, "Ann", "emerald", 1);
    window(&mut ann, |s| holds(s, "emerald", 1)).await;
    // Down, so that the emerald stays where Ann stands, and then she leaves it.
    ann.look(0.0, 90.0).await.unwrap();
    dig(&mut ann, PlayerActionKind::DropItem, [0, 0, 0], 1).await;
    let mut seen = others_until(&mut ann, |got| !dropped(got).is_empty()).await;
    scene::teleport(&instance, "Ann", [0.5, 63.0, 8.5]);
    // With data, the goat gets no helmet.
    scene::summon(&instance, "goat", [0.5, 63.0, 0.5], "{}");
    let emerald = Some(Some(item("emerald")));
    seen.extend(
        others_until(&mut ann, |got| {
            goat(got).is_some_and(|g| worn(got, g, MAIN_HAND) == emerald)
        })
        .await,
    );
    let goat = goat(&seen).unwrap();
    assert_eq!(worn(&seen, goat, HEAD).flatten(), None);
    let thrown = others_until(&mut ann, |got| {
        worn(got, goat, MAIN_HAND) == Some(None) && dropped(got).contains(&item("emerald"))
    })
    .await;
    assert_eq!(dropped(&thrown), [item("emerald")]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_goat_spawns_with_a_helmet_and_answers_clicks() {
    let (instance, mut ann) = world().await;
    scene::summon(&instance, "goat", [1.5, 63.0, 0.5], "");
    let helmet = Some(Some(item("iron_helmet")));
    let seen = others_until(&mut ann, |got| {
        goat(got).is_some_and(|g| worn(got, g, HEAD) == helmet)
    })
    .await;
    let goat = goat(&seen).unwrap();

    scene::give(&instance, "Ann", "carrot", 2);
    window(&mut ann, |s| holds(s, "carrot", 2)).await;
    ann.use_entity(goat, InteractionHand::MainHand)
        .await
        .unwrap();
    window(&mut ann, |s| holds(s, "carrot", 1)).await;

    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "glass_bottle", 1);
    window(&mut ann, |s| holds(s, "glass_bottle", 1)).await;
    ann.use_entity(goat, InteractionHand::MainHand)
        .await
        .unwrap();
    window(&mut ann, |s| holds(s, "honey_bottle", 1)).await;

    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "stick", 1);
    window(&mut ann, |s| holds(s, "stick", 1)).await;
    ann.use_entity(goat, InteractionHand::MainHand)
        .await
        .unwrap();
    // Long enough for the mind to have answered.
    let changed = |e: &Seen| match e {
        Seen::Screen(s) => s.window == 0 && !holds(s, "stick", 1),
        _ => false,
    };
    nothing_for(&mut ann, 1_000, changed).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_goat_with_no_ai_answers_a_click() {
    let (instance, mut ann) = world().await;
    scene::summon(&instance, "goat", [1.5, 63.0, 0.5], "{NoAI:1b}");
    let seen = others_until(&mut ann, |got| goat(got).is_some()).await;
    let goat = goat(&seen).unwrap();
    scene::give(&instance, "Ann", "carrot", 2);
    window(&mut ann, |s| holds(s, "carrot", 2)).await;
    ann.use_entity(goat, InteractionHand::MainHand)
        .await
        .unwrap();
    window(&mut ann, |s| holds(s, "carrot", 1)).await;
    instance.shutdown().await;
}
