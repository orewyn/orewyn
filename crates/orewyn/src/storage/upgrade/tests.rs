use std::sync::Arc;

use super::*;
use crate::model::world_upgrade::UPGRADE_BLOCK_ENTITY;
use crate::wire::Decode;
use block_entities::util::list;

fn chunk() -> NbtCompound {
    NbtCompound::new()
        .with("DataVersion", Nbt::Int(OLDEST))
        .with("mod:kept", Nbt::Int(7))
}

#[test]
fn an_upgrade_sets_the_data_version_and_keeps_unknown_keys() {
    let mut data = chunk();
    VanillaUpgrade::new(5000)
        .upgrade_nbt(UPGRADE_CHUNK, OLDEST, &mut data)
        .unwrap();
    assert_eq!(data.get("DataVersion"), Some(&Nbt::Int(5000)));
    assert_eq!(data.get("mod:kept"), Some(&Nbt::Int(7)));
}

#[test]
fn data_older_than_1_18_is_refused() {
    let err = VanillaUpgrade::new(5000)
        .upgrade_nbt(UPGRADE_CHUNK, 2730, &mut chunk())
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("2730") && err.contains("--forceUpgrade"),
        "{err}"
    );
}

/// The hotfix changed no data, but every reader asks for its own version.
#[test]
fn data_of_26_4_gets_the_data_version_of_26_4_1() {
    let upgrade = VanillaUpgrade::new(5141);
    let version = |nbt: &NbtCompound| nbt.get("DataVersion").cloned();
    let chunk = NbtCompound::new().with("DataVersion", Nbt::Int(5136));
    let out = upgrade.upgrade(UPGRADE_CHUNK, 5136, &encode_to_vec(&chunk));
    let out = NbtCompound::decode(&mut out.unwrap().as_slice()).unwrap();
    assert_eq!(version(&out), Some(Nbt::Int(5141)));
    let level = NbtCompound::new().with("Data", Nbt::Compound(chunk));
    let out = upgrade.upgrade(UPGRADE_LEVEL, 5136, &encode_to_vec(&level));
    let out = NbtCompound::decode(&mut out.unwrap().as_slice()).unwrap();
    let data = out.get("Data").and_then(Nbt::as_compound).unwrap();
    assert_eq!(version(data), Some(Nbt::Int(5141)));
}

fn compound(c: &[(&str, Nbt)]) -> Nbt {
    let mut out = NbtCompound::new();
    for (key, value) in c {
        out.insert(*key, value.clone());
    }
    Nbt::Compound(out)
}

fn text(s: &str) -> Nbt {
    Nbt::String(s.to_owned())
}

/// A 1.18 cow with a named helmet, on every path that carries entities.
#[test]
fn entities_are_upgraded_in_entity_files_and_chunks() {
    let helmet = compound(&[
        ("id", text("minecraft:iron_helmet")),
        ("Count", Nbt::Byte(1)),
    ]);
    let cow = compound(&[
        ("id", text("minecraft:cow")),
        (
            "ArmorItems",
            list(vec![compound(&[]), compound(&[]), compound(&[]), helmet]),
        ),
        ("CustomName", text("{\"text\":\"Bo\"}")),
    ]);
    for (kind, key) in [
        (UPGRADE_ENTITIES, "Entities"),
        (UPGRADE_CHUNK, "entities"),
        (UPGRADE_CHUNK, "orewyn:entities"),
    ] {
        let mut data = NbtCompound::new()
            .with("DataVersion", Nbt::Int(OLDEST))
            .with(key, list(vec![cow.clone()]));
        VanillaUpgrade::new(5141)
            .upgrade_nbt(kind, OLDEST, &mut data)
            .unwrap();
        assert_eq!(data.get("DataVersion"), Some(&Nbt::Int(5141)));
        let Some(Nbt::List(entities)) = data.get(key) else {
            panic!("no {key}");
        };
        let cow = entities.items()[0].as_compound().unwrap();
        assert!(cow.get("ArmorItems").is_none(), "{cow:?}");
        let head = cow
            .get("equipment")
            .and_then(Nbt::as_compound)
            .and_then(|e| e.get("head"))
            .and_then(Nbt::as_compound)
            .unwrap();
        assert_eq!(head.get("count"), Some(&Nbt::Int(1)));
        assert_eq!(
            cow.get("CustomName"),
            Some(&compound(&[("text", text("Bo"))]))
        );
    }
}

/// One entity of an entity chunk that `from` wrote, upgraded.
fn upgraded_entity(from: i32, entity: Nbt) -> NbtCompound {
    let mut data = NbtCompound::new().with("Entities", list(vec![entity]));
    VanillaUpgrade::new(5141)
        .upgrade_nbt(UPGRADE_ENTITIES, from, &mut data)
        .unwrap();
    let Some(Nbt::List(entities)) = data.get("Entities") else {
        panic!("no Entities");
    };
    entities.items()[0].as_compound().unwrap().clone()
}

#[test]
fn a_trident_keeps_its_stack_in_item() {
    let stack = compound(&[("id", text("minecraft:trident")), ("Count", Nbt::Byte(1))]);
    let trident = compound(&[("id", text("minecraft:trident")), ("Trident", stack)]);
    let trident = upgraded_entity(OLDEST, trident);
    assert!(trident.get("Trident").is_none(), "{trident:?}");
    let item = trident.get("item").and_then(Nbt::as_compound).unwrap();
    assert_eq!(item.get("count"), Some(&Nbt::Int(1)));
}

#[test]
fn a_clouds_particle_becomes_custom_particle() {
    let cloud = compound(&[
        ("id", text("minecraft:area_effect_cloud")),
        ("Particle", text("minecraft:flame")),
    ]);
    let cloud = upgraded_entity(OLDEST, cloud);
    assert!(cloud.get("Particle").is_none(), "{cloud:?}");
    assert_eq!(
        cloud.get("custom_particle"),
        Some(&compound(&[("type", text("minecraft:flame"))]))
    );
}

#[test]
fn a_falling_blocks_data_without_an_id_stays() {
    let stack = compound(&[("id", text("minecraft:stone")), ("Count", Nbt::Byte(1))]);
    let data = compound(&[("Items", list(vec![stack]))]);
    let falling = compound(&[
        ("id", text("minecraft:falling_block")),
        ("TileEntityData", data.clone()),
    ]);
    let falling = upgraded_entity(OLDEST, falling);
    assert_eq!(falling.get("TileEntityData"), Some(&data));
}

/// A stored chunk has the budget of stored NBT, not the 2 MiB of the network.
#[test]
fn a_chunk_over_the_network_budget_is_upgraded() {
    let data = chunk().with("mod:big", Nbt::LongArray(vec![0; 300_000]));
    let upgrade = crate::storage::anvil::Upgrade::new(Arc::new(VanillaUpgrade::new(5000)), false);
    let out = upgrade.apply("a chunk", UPGRADE_CHUNK, OLDEST, &data);
    let out = out.unwrap();
    assert_eq!(out.get("mod:big"), data.get("mod:big"));
}

proptest::proptest! {
    #[test]
    fn any_stored_data_is_upgraded_or_refused(
        bytes in proptest::collection::vec(proptest::prelude::any::<u8>(), 0..256),
        kind in proptest::sample::select(vec![
            UPGRADE_CHUNK,
            UPGRADE_LEVEL,
            UPGRADE_BLOCK_ENTITY,
            UPGRADE_ENTITIES,
        ]),
        from in OLDEST..5142,
    ) {
        // Also as the entries of a root compound.
        let compound = [&[10][..], &bytes, &[0]].concat();
        for input in [&bytes, &compound] {
            let _ = VanillaUpgrade::new(5141).upgrade(kind, from, input);
        }
    }
}
