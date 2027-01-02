//! Looting on the weapon of the player who kills a mob (issue #669).

use crate::common::scene;
use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::protocol::generated::types::{EntityDataValue, ItemStack};

use crate::common;
use crate::enchanted_tools::{ann, equip};
use crate::mobs_hurt::{config, hunt, next, spawned};
use common::building::item;
use common::worlds::others_until;

/// Looting in the enchantment registry, at a level that no roll can miss.
const LOOTING: (i32, i32) = (18, 100);

/// How many of `name` were dropped as items.
pub(crate) fn dropped(seen: &[Other], name: &str) -> i32 {
    let wanted = item(name);
    let values = seen.iter().filter_map(|o| match o {
        Other::Described { values, .. } => Some(values),
        _ => None,
    });
    let stacks = values.flatten().filter_map(|(_, value)| match value {
        EntityDataValue::ItemStack {
            value: ItemStack::Stack { count, item, .. },
        } if item.0 == wanted => Some(count.0),
        _ => None,
    });
    stacks.sum()
}

#[tokio::test]
async fn looting_adds_to_what_a_mob_that_a_player_kills_drops() {
    // A world without a seed gets a random one, and with it other draws of the zombie's loot:
    // Looting adds a rounded share of its level, which is nothing for one seed in about 70.
    let seeded = format!("{}seed = \"looting\"\n", config(None));
    let instance = scene::start(&seeded, "stone").await;
    let mut ann = ann(&instance).await;
    equip(&instance, &mut ann, 36, "diamond_sword", LOOTING, 0).await;
    // In daylight it burns, and a death by fire is nobody's blow, so Looting adds nothing.
    scene::time(&instance, 18_000);
    scene::summon(&instance, "zombie", [1.5, 63.0, 0.5], "");
    let seen = next(&mut ann.client, |s| !spawned(s, "zombie").is_empty()).await;
    let zombie = spawned(&seen, "zombie")[0];
    let mut seen = hunt("zombie", &instance, &mut ann.client, zombie).await;
    // What it dropped is on its way before a cow that is summoned now.
    scene::summon(&instance, "cow", [-8.0, 63.0, -8.0], "{NoAI:1b}");
    let cow = |got: &[Other]| !spawned(got, "cow").is_empty();
    seen.extend(others_until(&mut ann.client, cow).await);
    // Without Looting a zombie gives two pieces of flesh at most, and the rare drop that only
    // a player gets hardly ever comes. At this level the rare drop is certain, and the seed of
    // the world fixes what Looting adds.
    assert!(dropped(&seen, "rotten_flesh") > 2, "{seen:?}");
    let rare = ["iron_ingot", "carrot", "potato"];
    assert!(rare.iter().any(|n| dropped(&seen, n) > 0), "{seen:?}");
    instance.shutdown().await;
}
