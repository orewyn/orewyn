//! A plugin saves a dying player or mob as a totem does (issue #3379).

use crate::common::folders::vanilla_advancements;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Fought, Other, Seen, TestClient};

use crate::common;
use crate::common::building::{item, joined, world};
use crate::common::clock::InGame;
use crate::mobs_hurt::{config, next, spawned};
use common::answers::seen_until;
use common::clients::only;
use common::plugins;
use common::setups::told;
use common::worlds::fought_until;

/// The metadata index of the health of a living entity.
const HEALTH: u8 = 9;

/// Ann and Bob with the plugin, on a `world` config.
async fn arena_in(world: &str) -> (Instance, TestClient, TestClient, plugins::Dir) {
    let dir = scene::add(only("test:death-save"));
    let instance = common::building::start_plugins(&dir, world).await;
    let ann = joined(&instance, "Ann").await;
    let bob = joined(&instance, "Bob").await;
    (instance, ann, bob, dir)
}

async fn arena() -> (Instance, TestClient, TestClient, plugins::Dir) {
    arena_in(&world("survival", 0.5, None)).await
}

fn shows(seen: &Seen, item: i32) -> bool {
    matches!(seen, Seen::Screen(s) if s.window == 0
        && s.at(36).is_some_and(|i| i.item == item))
}

fn died(got: &[Fought]) -> bool {
    got.iter().any(|f| matches!(f, Fought::Died(_)))
}

#[tokio::test]
async fn a_saved_player_keeps_the_health_and_sees_the_item_that_the_plugin_names() {
    let (instance, mut ann, mut bob, _dir) = arena().await;
    scene::give(&instance, "Ann", "totem_of_undying", 1);
    let totem = item("totem_of_undying");
    told(&mut ann, |s| shows(s, totem)).await;
    scene::effect(&instance, "Ann", "instant_damage", 1, 10);
    let apple = Fought::Slot {
        slot: 0,
        item: Some(item("golden_apple")),
    };
    let back = Fought::Slot {
        slot: 0,
        item: Some(totem),
    };
    let got = fought_until(&mut ann, |got| got.contains(&back)).await;
    let at = |want: &dyn Fn(&Fought) -> bool| got.iter().position(want);
    let shown = at(&|f| *f == apple);
    let animated = at(&|f| matches!(f, Fought::Totem(_)));
    assert!(shown.is_some() && shown < animated, "{got:?}");
    assert!(animated < at(&|f| *f == back), "{got:?}");
    assert!(got.contains(&Fought::Health(7.0)), "{got:?}");
    assert!(!died(&got), "{got:?}");

    let watched = fought_until(&mut bob, |g| {
        g.iter().any(|f| matches!(f, Fought::Totem(_)))
    })
    .await;
    assert!(
        watched.iter().any(|f| matches!(f, Fought::Totem(_))),
        "{watched:?}"
    );

    // Against what bypasses invulnerability the plugin lets the death be.
    scene::teleport(&instance, "Ann", [0.5, -200.0, 0.5]);
    let got = fought_until(&mut ann, died).await;
    assert!(died(&got), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_saved_with_a_totem_earns_the_advancement_of_vanilla() {
    let world_dir = tempfile::tempdir().unwrap();
    let folder = world_dir.path().join("world");
    vanilla_advancements(&folder);
    let (instance, mut ann, _bob, _dir) = arena_in(&world("survival", 0.5, Some(&folder))).await;
    scene::give(&instance, "Ann", "totem_of_undying", 1);
    let totem = item("totem_of_undying");
    told(&mut ann, |s| shows(s, totem)).await;
    ann.swap_hands().await.unwrap();
    told(
        &mut ann,
        |s| matches!(s, Seen::Screen(s) if s.at(45).is_some_and(|i| i.item == totem)),
    )
    .await;
    scene::effect(&instance, "Ann", "instant_damage", 1, 10);
    let got = fought_until(&mut ann, |got| got.contains(&Fought::Health(7.0))).await;
    assert!(!died(&got), "{got:?}");
    instance.shutdown().await;

    let mut files = std::fs::read_dir(folder.join("players/advancements")).unwrap();
    let earned = files.any(|file| {
        let text = std::fs::read_to_string(file.unwrap().path()).unwrap();
        let saved: serde_json::Value = serde_json::from_str(&text).unwrap();
        saved["minecraft:adventure/totem_of_undying"]["criteria"]["used_totem"].is_string()
    });
    assert!(earned);
}

#[tokio::test]
async fn the_plugin_learns_what_the_dying_hold() {
    let (instance, mut ann, _bob, _dir) = arena().await;
    scene::give(&instance, "Ann", "totem_of_undying", 1);
    let totem = item("totem_of_undying");
    told(&mut ann, |s| shows(s, totem)).await;
    scene::effect(&instance, "Ann", "instant_damage", 1, 10);
    let holds = Seen::Message("holds Some(\"minecraft:totem_of_undying\") None".into());
    let got = seen_until(&mut ann, |got| got.contains(&holds)).await;
    assert!(got.contains(&holds), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_saved_mob_keeps_the_health_and_shows_the_totem() {
    let (instance, mut ann, mut bob, _dir) = arena_in(&config(None)).await;
    scene::give(&instance, "Ann", "iron_sword", 1);
    scene::summon(&instance, "cow", [1.5, 63.0, 0.5], "{NoAI:1b}");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    scene::meet(&instance, "Ann", "@e[type=cow,limit=1]");
    // Two swings of the sword, each at full strength: the second would kill.
    for _ in 0..2 {
        ann.others_in(Duration::from_millis(900)).await.unwrap();
        ann.attack(cow).await.unwrap();
    }
    let totem = Fought::Totem(cow);
    let got = fought_until(&mut ann, |g| g.contains(&totem)).await;
    assert!(got.contains(&totem), "{got:?}");
    assert!(!got.contains(&Fought::Fell(cow)), "{got:?}");
    // Bob, who has read nothing yet, sees the health that is left.
    let healed = |seen: &[Other]| seen.iter().any(|o| health_is(o, cow, 3.0));
    let seen = next(&mut bob, healed).await;
    assert!(healed(&seen), "{seen:?}");
    instance.shutdown().await;
}

/// Whether `seen` shows the entity `of` with this health.
fn health_is(seen: &Other, of: i32, health: f32) -> bool {
    let Other::Described { id, values } = seen else {
        return false;
    };
    let health = EntityDataValue::Float { value: health };
    *id == of
        && values
            .iter()
            .any(|(index, value)| *index == HEALTH && *value == health)
}
