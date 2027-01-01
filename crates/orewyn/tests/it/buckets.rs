//! A bucket lets its mob out with its looks. A plugin takes it up.

use crate::common::clock::{self, InGame};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{DataComponent, DyeColor, InteractionHand};
use orewyn::protocol::{Nbt, TextComponent, VarInt};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use crate::common::scene;
use common::building::{HOTBAR, inventory, item, joined, passes, world};
use common::worlds::{entity_kind, seen_until};

/// The inventory slot of the first hotbar slot.
const HELD: usize = 36;

/// Ann on a stone floor whose top is at y = 63.
async fn ann(mode: &str) -> (Instance, TestClient) {
    let instance = scene::start(&world(mode, 0.5, None), "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

/// Everything seen of entities until `done` finds what it looks for.
async fn others<T>(client: &mut TestClient, done: impl Fn(&[Other]) -> Option<T>) -> T {
    let deadline = clock::now() + Duration::from_secs(30);
    let mut all = Vec::new();
    loop {
        if let Some(found) = done(&all) {
            return found;
        }
        assert!(clock::now() < deadline, "{all:#?}");
        all.extend(client.others_in(Duration::from_millis(100)).await.unwrap());
    }
}

/// The ID of the next entity of `kind` that appears.
async fn appeared(client: &mut TestClient, kind: &str) -> i32 {
    let wanted = entity_kind(kind);
    others(client, |seen| {
        seen.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
            _ => None,
        })
    })
    .await
}

fn holds(got: &[Seen], bucket: &str) -> bool {
    let held = inventory(got).and_then(|s| s.at(HELD));
    held.is_some_and(|s| s.item == item(bucket))
}

#[tokio::test]
async fn without_a_plugin_a_water_bucket_takes_no_fish() {
    let (instance, mut ann) = ann("survival").await;
    scene::summon(&instance, "cod", [1.5, 63.0, 0.5], "");
    let cod = appeared(&mut ann, "cod").await;
    scene::give(&instance, "Ann", "water_bucket", 1);
    seen_until(&mut ann, |_, got| holds(got, "water_bucket")).await;
    ann.use_entity(cod, InteractionHand::MainHand)
        .await
        .unwrap();
    // The client has filled its bucket already, so it is shown the hand again.
    seen_until(&mut ann, |_, got| holds(got, "water_bucket")).await;
    instance.shutdown().await;
}

/// Lets the mob of `bucket` out with `looks`. Returns what clients saw of it.
async fn let_out(bucket: &str, kind: &str, looks: Vec<DataComponent>) -> String {
    let (instance, mut ann) = ann("creative").await;
    // The water goes against the block above the player's head, and the mob with it.
    scene::block(&instance, [0, 66, 0], "stone");
    passes(&mut ann, [0, 66, 0], "stone").await;
    ann.set_creative_stack(HOTBAR, item(bucket), 1, looks)
        .await
        .unwrap();
    ann.look(0.0, -75.0).await.unwrap();
    ann.use_item(InteractionHand::MainHand, (0.0, -75.0), 1)
        .await
        .unwrap();
    let wanted = entity_kind(kind);
    let data = others(&mut ann, |seen| {
        let id = seen.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
            _ => None,
        })?;
        let data = seen.iter().find_map(|o| match o {
            Other::Described { id: of, values } if *of == id => Some(format!("{values:?}")),
            _ => None,
        })?;
        Some(data)
    })
    .await;
    instance.shutdown().await;
    data
}

fn name(of: &str) -> DataComponent {
    let value = TextComponent::from_nbt(Nbt::String(of.into())).unwrap();
    DataComponent::CustomName { value }
}

#[tokio::test]
async fn a_tropical_fish_is_let_out_with_its_name_pattern_and_colours() {
    let looks = vec![
        name("Nemo"),
        // Stripey: the second pattern of the large body.
        DataComponent::TropicalFishPattern {
            value: VarInt(0x101),
        },
        DataComponent::TropicalFishBaseColor {
            value: DyeColor::Orange,
        },
        DataComponent::TropicalFishPatternColor {
            value: DyeColor::Blue,
        },
    ];
    let data = let_out("tropical_fish_bucket", "tropical_fish", looks).await;
    assert!(data.contains("Nemo"), "{data}");
    let variant = 0x101 | 1 << 16 | 11 << 24;
    assert!(data.contains(&variant.to_string()), "{data}");
}

#[tokio::test]
async fn an_axolotl_is_let_out_with_its_colour() {
    // Cyan.
    let looks = vec![DataComponent::AxolotlVariant { value: VarInt(3) }];
    let data = let_out("axolotl_bucket", "axolotl", looks).await;
    assert!(data.contains("18, Int"), "{data}");
}

#[tokio::test]
async fn a_dispenser_lets_a_named_cod_out() {
    let (instance, mut ann) = ann("creative").await;
    let dispenser = concat!(
        "dispenser[facing=up]{Items:[{Slot:0b,id:\"minecraft:cod_bucket\",",
        "count:1,components:{\"minecraft:custom_name\":\"Nemo\"}}]}"
    );
    scene::block(&instance, [2, 63, 0], dispenser);
    scene::block(&instance, [3, 63, 0], "redstone_block");
    let cod = entity_kind("cod");
    others(&mut ann, |seen| {
        let id = seen.iter().find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == cod => Some(*id),
            _ => None,
        })?;
        seen.iter()
            .any(|o| {
                matches!(o, Other::Described { id: of, values }
                    if *of == id && format!("{values:?}").contains("Nemo"))
            })
            .then_some(())
    })
    .await;
    instance.shutdown().await;
}
