//! What an item says of the chick, the armour stand or the mob that it becomes, as a second
//! player sees it (issue #1167).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::protocol::VarInt;
use orewyn::protocol::generated::types::{EntityDataValue, InteractionHand};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{joined, start, world};
use crate::common::worlds::entity_kind;
use crate::saved_looks::described;

const NAMED: &str = r#"components:{"minecraft:custom_name":"Bella"}"#;
const COLD: i32 = 0;
const WARM: i32 = 2;

async fn got(client: &mut TestClient, ms: u64) -> Vec<Other> {
    client.others_for(Duration::from_millis(ms)).await.unwrap()
}

/// The IDs of the entities of a type that appeared.
fn appeared(of: &[Other], name: &str) -> Vec<i32> {
    let wanted = entity_kind(name);
    of.iter()
        .filter_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
            _ => None,
        })
        .collect()
}

pub(crate) fn named_bella((index, value): &(u8, EntityDataValue)) -> bool {
    matches!(value, EntityDataValue::OptionalComponent { value: Some(name) }
        if *index == 2 && format!("{name:?}").contains("Bella"))
}

/// Checks that chicks appeared, each of the variant `wanted`.
fn assert_chicks(of: &[Other], wanted: i32) {
    let chicks = appeared(of, "chicken");
    assert!(!chicks.is_empty(), "no egg of so many hatched");
    let variant = EntityDataValue::ChickenVariant {
        value: VarInt(wanted),
    };
    for chick in chicks {
        let data = described(of, chick);
        assert!(data.contains(&(18, variant.clone())), "{data:?}");
    }
}

#[tokio::test]
async fn a_dispensed_stand_and_mob_have_the_name_and_data_of_their_item() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    let small = r#"components:{"minecraft:custom_name":"Bella","minecraft:entity_data":{id:"minecraft:armor_stand",Small:1b}}"#;
    for (x, item, data) in [(2, "armor_stand", small), (5, "pig_spawn_egg", NAMED)] {
        instance.command(&format!(
            "setblock {x} 63 0 dispenser[facing=up]{{Items:[{{Slot:0b,id:\"minecraft:{item}\",count:1,{data}}}]}}"
        ));
    }
    got(&mut bob, 500).await;
    instance.command("setblock 2 63 1 redstone_block");
    instance.command("setblock 5 63 1 redstone_block");
    let seen = got(&mut bob, 1_500).await;
    for kind in ["armor_stand", "pig"] {
        let ids = appeared(&seen, kind);
        assert_eq!(ids.len(), 1, "{kind}: {seen:?}");
        let data = described(&seen, ids[0]);
        assert!(data.iter().any(named_bella), "{kind}: {data:?}");
    }
    let stand = described(&seen, appeared(&seen, "armor_stand")[0]);
    let small = (15, EntityDataValue::Byte { value: 1 });
    assert!(stand.contains(&small), "{stand:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn dispensed_blue_eggs_hatch_cold_chicks() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    // 128 eggs, one of which in 8 hatches.
    instance.command(
        "fill 2 63 0 17 63 0 dispenser[facing=up]{Items:[{Slot:0b,id:\"minecraft:blue_egg\",count:8}]}",
    );
    got(&mut bob, 500).await;
    let mut seen = Vec::new();
    for _ in 0..8 {
        instance.command("fill 2 63 1 17 63 1 redstone_block");
        seen.extend(got(&mut bob, 300).await);
        instance.command("fill 2 63 1 17 63 1 air");
        seen.extend(got(&mut bob, 300).await);
    }
    seen.extend(got(&mut bob, 2_000).await);
    assert_chicks(&seen, COLD);
    instance.shutdown().await;
}

#[tokio::test]
async fn thrown_brown_eggs_hatch_warm_chicks() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    // Eggs stack to 16, so 8 slots of the hotbar.
    instance.command("give Ann brown_egg 128");
    got(&mut ann, 600).await;
    got(&mut bob, 300).await;
    let mut seen = Vec::new();
    for slot in 0..8 {
        ann.select_slot(slot).await.unwrap();
        for i in 0..16 {
            let sequence = i32::from(slot) * 16 + i;
            ann.use_item(InteractionHand::MainHand, (180.0, 45.0), sequence)
                .await
                .unwrap();
        }
        seen.extend(got(&mut bob, 300).await);
    }
    seen.extend(got(&mut bob, 2_000).await);
    assert_chicks(&seen, WARM);
    instance.shutdown().await;
}
