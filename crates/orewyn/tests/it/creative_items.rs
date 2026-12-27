//! What a creative player's item keeps once the instance has stored it.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::DataComponent;
use orewyn::tools::testclient::protocol::{Nbt, NbtCompound};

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
