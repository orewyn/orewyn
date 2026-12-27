//! What a creative player's item keeps once the instance has stored it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::play::serverbound::SetCreativeModeSlot;
use orewyn::tools::testclient::protocol::generated::types::{
    ContainerInput, DataComponent, UntrustedItemStack,
};
use orewyn::tools::testclient::protocol::{Nbt, NbtCompound, TextComponent};

use crate::common::building::{HOTBAR, item, start, world};
use crate::common::inventory::Player;
use crate::common::worlds::join;

async fn ann(instance: &Instance) -> Player {
    let mut ann = Player::new(join(instance, "Ann").await.0);
    ann.wait(1500).await;
    ann
}

#[tokio::test]
async fn a_lock_and_a_loot_table_stay_on_an_item_over_a_restart() {
    let save = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&save.path().join("world")));
    let instance = start(&config, "stone").await;
    let text = |value: &str| Nbt::String(value.to_owned());
    let compound = |key, value| Nbt::Compound(NbtCompound::new().with(key, value));
    let components = vec![
        DataComponent::Lock {
            value: compound("items", text("minecraft:stick")),
        },
        DataComponent::ContainerLoot {
            value: compound("loot_table", text("minecraft:chests/simple_dungeon")),
        },
    ];
    ann(&instance)
        .await
        .client
        .set_creative_stack(HOTBAR, item("chest"), 1, components)
        .await
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let ann = ann(&instance).await;
    let (_, told) = ann.own.components.first().unwrap();
    for expected in ["Lock", "minecraft:stick", "ContainerLoot", "simple_dungeon"] {
        assert!(told.contains(expected), "{told}");
    }
    instance.shutdown().await;
}

/// `levels` compounds inside one another.
fn nested(levels: usize) -> NbtCompound {
    let mut compound = NbtCompound::new().with("end", Nbt::Int(1));
    for _ in 1..levels {
        compound = NbtCompound::new().with("in", Nbt::Compound(compound));
    }
    compound
}

#[tokio::test]
async fn data_that_nests_too_deep_does_not_replace_a_stack() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    for (name, levels) in [("stick", 100), ("diamond", 510)] {
        let value = nested(levels);
        ann.client
            .set_creative_stack(
                HOTBAR,
                item(name),
                1,
                vec![DataComponent::CustomData { value }],
            )
            .await
            .unwrap();
        ann.wait(500).await;
    }
    // The instance answers the refused packet with what the slot holds.
    let held = ann.own.at(usize::try_from(HOTBAR).unwrap()).unwrap();
    assert_eq!(held.item, item("stick"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_stack_with_too_much_data_to_keep_cannot_be_moved() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    let long = "x".repeat(20_000);
    instance.command(&format!(
        "setblock 1 63 1 chest{{Items:[{{Slot:0b,id:\"minecraft:stick\",count:1,\
         components:{{\"minecraft:custom_data\":{{a:\"{long}\",b:\"{long}\"}}}}}}]}}"
    ));
    ann.wait(1000).await;
    ann.use_on([1, 63, 1]).await;
    ann.wait(500).await;
    let (window, _) = ann.opened.unwrap();
    ann.click(window, 0, 0, ContainerInput::QuickMove).await;
    ann.wait(500).await;
    ann.client.close_window(window).await.unwrap();
    ann.wait(500).await;
    let (slot, _) = *ann.own.slots.first().unwrap();

    let slot = i16::try_from(slot).unwrap();
    // Only a window that the instance sends again fills this.
    ann.own.slots.clear();
    ann.client
        .send_packet(&SetCreativeModeSlot {
            slot,
            item: UntrustedItemStack::Empty,
        })
        .await
        .unwrap();
    ann.wait(500).await;
    let held = ann.own.at(usize::try_from(slot).unwrap()).unwrap();
    assert_eq!(held.item, item("stick"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_value_that_a_client_cannot_read_is_not_kept() {
    let save = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&save.path().join("world")));
    let instance = start(&config, "stone").await;
    let compound = |key: &str, value: &str| {
        Nbt::Compound(NbtCompound::new().with(key, Nbt::String(value.to_owned())))
    };
    let components = vec![
        DataComponent::Lock {
            value: compound("items", "#minecraft:nothing"),
        },
        DataComponent::ContainerLoot {
            value: compound("loot_table", "minecraft:chests/simple_dungeon"),
        },
    ];
    ann(&instance)
        .await
        .client
        .set_creative_stack(HOTBAR, item("chest"), 1, components)
        .await
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let ann = ann(&instance).await;
    let (_, told) = ann.own.components.first().unwrap();
    assert!(told.contains("ContainerLoot"), "{told}");
    assert!(!told.contains("Lock"), "{told}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_text_that_a_client_cannot_decode_is_left_out_of_an_item() {
    let save = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&save.path().join("world")));
    let instance = start(&config, "stone").await;
    let nonsense = Nbt::Compound(NbtCompound::new().with("nonsense", Nbt::Int(1)));
    let components = vec![
        DataComponent::CustomName {
            value: TextComponent::from_nbt(nonsense).unwrap(),
        },
        DataComponent::ItemName {
            value: TextComponent::plain("Sword"),
        },
    ];
    ann(&instance)
        .await
        .client
        .set_creative_stack(HOTBAR, item("stick"), 1, components)
        .await
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let ann = ann(&instance).await;
    let (_, told) = ann.own.components.first().unwrap();
    assert!(told.contains("Sword"), "{told}");
    assert!(!told.contains("nonsense"), "{told}");
    instance.shutdown().await;
}
