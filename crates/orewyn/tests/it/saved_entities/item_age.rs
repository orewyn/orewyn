//! The `Age` of a saved item may be below zero: it counts up from there, and an item at
//! -32768 never despawns (issue 3650).

use orewyn::wire::{Nbt, NbtCompound};
use uuid::Uuid;

use super::{comes_back_with, config, create, doubles, stored, uuid_tag, write};
use crate::common::building::joined;
use crate::common::scene;

const AGELESS: Uuid = Uuid::from_u128(0x3650);
const YOUNG: Uuid = Uuid::from_u128(0x3651);

/// An item as vanilla writes it.
fn item(uuid: Uuid, x: f64, age: i16) -> NbtCompound {
    let stack = NbtCompound::new()
        .with("id", Nbt::String("minecraft:diamond".into()))
        .with("count", Nbt::Int(1));
    NbtCompound::new()
        .with("id", Nbt::String("minecraft:item".into()))
        .with("UUID", uuid_tag(uuid))
        .with("Pos", doubles([x, 63.0, 5.5]))
        .with("Item", Nbt::Compound(stack))
        .with("Age", Nbt::Short(age))
}

#[tokio::test]
async fn a_negative_age_of_an_item_is_kept_and_counts_up() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = config(&path);
    create(&config).await;
    write(
        &path,
        &[item(AGELESS, 3.5, -32768), item(YOUNG, 7.5, -20_000)],
    );

    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    comes_back_with(&instance, &mut ann, "Ann", AGELESS).await;
    instance.shutdown().await;

    let saved = stored(&path);
    let age = |uuid: Uuid| {
        let tag = uuid_tag(uuid);
        saved
            .iter()
            .map(orewyn::storage::anvil::entity::Entity::encode)
            .find(|e| e.get("UUID") == Some(&tag))
            .and_then(|e| match e.get("Age") {
                Some(Nbt::Short(age)) => Some(*age),
                _ => None,
            })
    };
    assert_eq!(age(AGELESS), Some(-32768), "{saved:?}");
    assert!(
        matches!(age(YOUNG), Some(age) if (-19_999..0).contains(&age)),
        "{saved:?}"
    );
}
