//! Values of the right shape that vanilla's save codecs still have limits on.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn_protocol::{Nbt, NbtCompound, snbt};

use crate::components::codec;

/// Values of the right shape that vanilla's save codecs still refuse: a tag that does not exist,
/// a property that the block does not have, a behaviour without its fields, a number outside
/// its range.
#[test]
fn a_value_that_vanilla_cannot_read_is_not_kept() {
    let codec = codec();
    let mut kept = Vec::new();
    for (name, snbt) in [
        (
            "minecraft:debug_stick_state",
            r#"{"minecraft:oak_stairs":"nothing"}"#,
        ),
        ("minecraft:lock", r##"{items:"#minecraft:nothing"}"##),
        ("minecraft:lock", r#"{predicates:{"minecraft:damage":1}}"#),
        (
            "minecraft:lock",
            r#"{predicates:{"minecraft:trim":{material:"minecraft:nothing"}}}"#,
        ),
        (
            "minecraft:dispense_behavior",
            r#"[{type:"minecraft:shoot_projectile"}]"#,
        ),
        ("minecraft:max_stack_size", "1000"),
        ("minecraft:max_damage", "0"),
        ("minecraft:enchantments", r#"{"minecraft:sharpness":300}"#),
        ("minecraft:attack_range", "{max_reach:100.0f}"),
        ("minecraft:use_cooldown", "{seconds:0.0f}"),
        (
            "minecraft:container",
            r#"[{slot:0,item:{id:"minecraft:stick",count:100}}]"#,
        ),
        (
            "minecraft:tool",
            r##"{rules:[{blocks:"#minecraft:nothing"}]}"##,
        ),
        (
            "minecraft:can_break",
            r#"{predicates:{"minecraft:custom_data":1}}"#,
        ),
        ("minecraft:can_break", "[]"),
    ] {
        let patch = codec.patch(&NbtCompound::new().with(name, parsed(snbt)));
        if !patch.changes.added.is_empty() {
            kept.push(format!("{name} {snbt}"));
        }
    }
    assert!(kept.is_empty(), "{}", kept.join("\n"));
}

#[test]
fn a_value_that_vanilla_reads_is_kept() {
    let codec = codec();
    let mut lost = Vec::new();
    for (name, snbt) in [
        (
            "minecraft:debug_stick_state",
            r#"{"minecraft:oak_stairs":"facing"}"#,
        ),
        (
            "minecraft:lock",
            r##"{items:"#minecraft:logs",count:{min:1,max:2}}"##,
        ),
        (
            "minecraft:lock",
            r#"{predicates:{"minecraft:damage":{durability:{min:1}},
            "minecraft:enchantments":[{enchantments:"minecraft:sharpness",levels:2}],
            "minecraft:container":{items:{size:1,contains:[{items:"minecraft:stick"}]}},
            "minecraft:custom_data":"{a:1}","minecraft:food":{}}}"#,
        ),
        (
            "minecraft:dispense_behavior",
            r#"[{type:"minecraft:shoot_projectile",offset:[0.0d,0.0d,1.0d],scale:1.0d,
            uncertainty:6.0f,power:1.1f,sound:{sound:"minecraft:block.anvil.land",volume:1.0f,
            pitch:{type:"minecraft:uniform",min_inclusive:0.5f,max_exclusive:1.0f}}},
            {type:"minecraft:transform_block",transformer:"minecraft:axe"}]"#,
        ),
    ] {
        let patch = codec.patch(&NbtCompound::new().with(name, parsed(snbt)));
        if patch.changes.added.is_empty() {
            lost.push(format!("{name} {snbt}"));
        }
    }
    assert!(lost.is_empty(), "{}", lost.join("\n"));
}

fn parsed(text: &str) -> Nbt {
    let compound = snbt::parse(&format!("{{v:{text}}}")).unwrap();
    compound.get("v").unwrap().clone()
}
