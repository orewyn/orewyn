use crate::protocol::{Nbt, NbtCompound};

use super::item;
use crate::storage::upgrade::block_entities::util::{compound, compound_at, list, text_tag};

fn stack(id: &str, tag: Nbt) -> NbtCompound {
    NbtCompound::new()
        .with("id", text_tag(id))
        .with("Count", Nbt::Byte(1))
        .with("Slot", Nbt::Byte(3))
        .with("tag", tag)
}

fn components(c: &NbtCompound) -> &NbtCompound {
    compound_at(c, "components").unwrap()
}

#[test]
fn enchantments_damage_name_and_unknown_tags_move() {
    let enchantment = compound([
        ("id", text_tag("minecraft:sharpness")),
        ("lvl", Nbt::Short(5)),
    ]);
    let name = text_tag("{\"text\":\"Sting\"}");
    let mut sword = stack(
        "minecraft:iron_sword",
        compound([
            ("Damage", Nbt::Int(12)),
            ("RepairCost", Nbt::Int(0)),
            ("Enchantments", list(vec![enchantment])),
            ("display", compound([("Name", name.clone())])),
            ("mod:data", Nbt::Int(9)),
        ]),
    );
    item(&mut sword).unwrap();
    let got = components(&sword);
    assert_eq!(sword.get("count"), Some(&Nbt::Int(1)));
    assert_eq!(sword.get("Slot"), Some(&Nbt::Byte(3)));
    assert_eq!(got.get("minecraft:damage"), Some(&Nbt::Int(12)));
    assert!(got.get("minecraft:repair_cost").is_none());
    assert_eq!(got.get("minecraft:custom_name"), Some(&name));
    let levels = compound([("minecraft:sharpness", Nbt::Int(5))]);
    let want = compound([("levels", levels)]);
    assert_eq!(got.get("minecraft:enchantments"), Some(&want));
    let custom = compound([("mod:data", Nbt::Int(9))]);
    assert_eq!(got.get("minecraft:custom_data"), Some(&custom));
}

#[test]
fn a_chest_item_keeps_its_contents_as_a_container() {
    let stored = compound([
        ("Slot", Nbt::Byte(4)),
        ("id", text_tag("minecraft:stone")),
        ("count", Nbt::Int(2)),
    ]);
    let block_entity = compound([
        ("id", text_tag("minecraft:shulker_box")),
        ("Items", list(vec![stored])),
    ]);
    let mut shulker = stack(
        "minecraft:shulker_box",
        compound([("BlockEntityTag", block_entity)]),
    );
    item(&mut shulker).unwrap();
    let got = components(&shulker);
    assert!(got.get("minecraft:block_entity_data").is_none());
    let inner = compound([("id", text_tag("minecraft:stone")), ("count", Nbt::Int(2))]);
    let want = list(vec![compound([("slot", Nbt::Int(4)), ("item", inner)])]);
    assert_eq!(got.get("minecraft:container"), Some(&want));
}

#[test]
fn block_predicates_are_parsed() {
    let destroy = list(vec![text_tag("minecraft:oak_log[axis=y]{a:1}")]);
    let mut axe = stack("minecraft:iron_axe", compound([("CanDestroy", destroy)]));
    item(&mut axe).unwrap();
    let predicate = compound([
        ("blocks", text_tag("minecraft:oak_log")),
        ("state", compound([("axis", text_tag("y"))])),
        ("nbt", text_tag("{a:1}")),
    ]);
    let want = compound([("predicates", list(vec![predicate]))]);
    assert_eq!(components(&axe).get("minecraft:can_break"), Some(&want));
}
