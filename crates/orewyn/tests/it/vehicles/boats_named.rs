//! A named boat keeps its name when it is placed, opened and broken (issue #2790).

use orewyn::protocol::generated::types::{DataComponent, EntityDataValue, ItemStack};
use orewyn::protocol::{Nbt, TextComponent};
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{joined, world};
use crate::common::inventory::Player;
use crate::common::scene;
use crate::common::worlds::others_until;
use crate::minecarts::{open, others, spawned};

fn post() -> TextComponent {
    TextComponent::from_nbt(Nbt::String("Post".into())).unwrap()
}

/// Whether the client was told that the entity `id` is named and shows that name.
fn told_name(got: &[Other], id: i32) -> bool {
    got.iter().any(|o| match o {
        Other::Described { id: of, values } if *of == id => values.iter().any(|(index, v)| {
            *index == 2
                && matches!(v, EntityDataValue::OptionalComponent { value: Some(name) }
                    if format!("{name:?}").contains("\"Post\""))
        }),
        _ => false,
    })
}

/// Whether the client was shown a dropped item with the name.
fn named_item(got: &[Other]) -> bool {
    let name = DataComponent::CustomName { value: post() };
    got.iter().any(|o| {
        matches!(o, Other::Described { values, .. } if values.iter().any(|(_, v)| matches!(v,
            EntityDataValue::ItemStack { value: ItemStack::Stack { components, .. } }
                if components.changes.added.contains(&name))))
    })
}

/// The first entity that appears and has the name.
async fn named_boat(client: &mut TestClient) -> i32 {
    let got = others_until(client, |got| {
        spawned(got).iter().any(|s| told_name(got, s.0))
    })
    .await;
    let found = spawned(&got).iter().find(|s| told_name(&got, s.0)).copied();
    found.unwrap_or_else(|| panic!("{got:?}")).0
}

#[tokio::test]
async fn a_named_boat_has_its_name_on_the_water_on_its_screen_and_on_its_item() {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::fill(&instance, [2, 62, -4], [14, 62, 4], "minecraft:water");
    others(&mut ann, 500).await;
    scene::give(&instance, "Ann", "oak_chest_boat[custom_name=\"Post\"]", 1);
    others(&mut ann, 300).await;
    // East and down, at the water.
    ann.use_item(InteractionHand::MainHand, (-90.0, 35.0), 1)
        .await
        .unwrap();
    let boat = named_boat(&mut ann).await;
    // Sneaking opens the chest instead of getting in.
    ann.sneak(true).await.unwrap();
    let mut ann = Player::new(ann);
    open(&mut ann, boat).await;
    assert_eq!(ann.title, "Post");
    ann.close().await;

    let mut got = Vec::new();
    for _ in 0..20 {
        ann.client.attack(boat).await.unwrap();
        got.extend(others(&mut ann.client, 300).await);
        if named_item(&got) {
            break;
        }
    }
    assert!(named_item(&got), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dispenser_keeps_the_name_of_a_boat() {
    let instance = scene::start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::block(&instance, [3, 62, 1], "water");
    scene::block(
        &instance,
        [3, 63, 0],
        "dispenser[facing=south]{Items:[{Slot:0b,id:\"minecraft:oak_boat\",\
         count:1,components:{\"minecraft:custom_name\":\"Post\"}}]}",
    );
    others(&mut ann, 300).await;
    scene::block(&instance, [3, 63, -1], "redstone_block");
    named_boat(&mut ann).await;
    instance.shutdown().await;
}
