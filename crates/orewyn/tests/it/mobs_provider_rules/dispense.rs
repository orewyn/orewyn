//! A dispenser takes from a plugin's mob what the plugin's rules name.

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use super::world;
use crate::common::building::item;
use crate::common::mobs::dropped;
use crate::common::worlds::{entity_kind, others_until, seen};

/// Puts a goat with a helmet before a dispenser that holds one `tool`, powers it, and gives
/// the items that drop.
async fn dispensed(instance: &Instance, ann: &mut TestClient, tool: &str) -> Vec<i32> {
    instance.command(&format!(
        "setblock 3 63 2 dispenser[facing=west]{{Items:[{{Slot:0b,id:\"minecraft:{tool}\",count:1}}]}}"
    ));
    instance.command(
        "summon goat 2.5 63 2.5 {NoAI:1b,equipment:{head:{id:\"minecraft:iron_helmet\",count:1}}}",
    );
    let kind = entity_kind("goat");
    let there = |o: &Other| matches!(o, Other::Spawned { kind: k, .. } if *k == kind);
    others_until(ann, |got| got.iter().any(there)).await;
    instance.command("setblock 4 63 2 redstone_block");
    let after = others_until(ann, |got| !dropped(got).is_empty()).await;
    dropped(&after)
}

#[tokio::test]
async fn a_dispenser_shears_and_brushes_by_the_rules_of_the_plugin() {
    let (instance, mut ann) = world("test:herd").await;
    // The console sets no block before the chunk is there.
    seen(&mut ann, 1_500).await;
    let taken = dispensed(&instance, &mut ann, "shears").await;
    assert_eq!(taken, [item("iron_helmet")]);
    instance.command("setblock 4 63 2 air");
    instance.command("setblock 3 63 2 air");
    instance.command("kill @e[type=!player]");
    let taken = dispensed(&instance, &mut ann, "brush").await;
    assert_eq!(taken, [item("flint")]);
    instance.shutdown().await;
}
