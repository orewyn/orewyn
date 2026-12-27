//! Looting on the weapon of the player who kills a mob (issue #669).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::protocol::generated::types::{EntityDataValue, ItemStack};

use crate::common;
use crate::enchanted_tools::{ann, equip};
use crate::mobs_hurt::{config, hunt, next, spawned};
use common::building::{item, start};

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
    let instance = start(&config(None), "stone").await;
    let mut ann = ann(&instance).await;
    equip(&instance, &mut ann, 36, "diamond_sword", LOOTING, 0).await;
    // In daylight it burns, and a death by fire is nobody's blow, so Looting adds nothing.
    instance.command("time set midnight");
    // Looting adds a rounded share of its level, which is nothing in about one kill of fifty,
    // so she kills up to three zombies.
    let mut seen = Vec::new();
    for _ in 0..3 {
        instance.command("summon zombie 1.5 63 0.5");
        let came = next(&mut ann.client, |s| !spawned(s, "zombie").is_empty()).await;
        let zombie = spawned(&came, "zombie")[0];
        seen = hunt("zombie", &instance, &mut ann.client, zombie).await;
        seen.extend(
            ann.client
                .others_for(Duration::from_millis(500))
                .await
                .unwrap(),
        );
        if dropped(&seen, "rotten_flesh") > 2 {
            break;
        }
    }
    // Without Looting a zombie gives two pieces of flesh at most, and the rare drop that only
    // a player gets hardly ever comes. At this level the rare drop is certain.
    assert!(dropped(&seen, "rotten_flesh") > 2, "{seen:?}");
    let rare = ["iron_ingot", "carrot", "potato"];
    assert!(rare.iter().any(|n| dropped(&seen, n) > 0), "{seen:?}");
    instance.shutdown().await;
}
