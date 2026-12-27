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

/// The answers of vanilla's text codec, as the name of an item.
#[test]
fn a_name_is_kept_where_vanillas_text_codec_reads_it() {
    let codec = codec();
    let mut wrong = Vec::new();
    let cases = include_str!("../components/text.txt").lines();
    for line in cases.filter(|l| !l.starts_with('#')) {
        let (answer, text) = line.split_once(' ').unwrap();
        let components = NbtCompound::new().with("minecraft:custom_name", parsed(text));
        let kept = !codec.patch(&components).changes.added.is_empty();
        if kept != (answer == "ok") {
            wrong.push(line);
        }
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn every_place_of_a_text_is_checked() {
    let codec = codec();
    let kept = |name: &str, value: &str| {
        let components = NbtCompound::new().with(name, parsed(value));
        !codec.patch(&components).changes.added.is_empty()
    };
    let places = [
        ("minecraft:item_name", "TEXT"),
        ("minecraft:lore", r#"["a",TEXT]"#),
        (
            "minecraft:written_book_content",
            r#"{title:"t",author:"a",pages:[TEXT]}"#,
        ),
        (
            "minecraft:written_book_content",
            r#"{title:"t",author:"a",pages:[{raw:"a",filtered:TEXT}]}"#,
        ),
        (
            "minecraft:block_entity_data",
            r#"{id:"minecraft:sign",front_text:{messages:[TEXT,"","",""],color:"black",has_glowing_text:0b}}"#,
        ),
        (
            "minecraft:block_entity_data",
            r#"{id:"minecraft:chest",CustomName:TEXT}"#,
        ),
        (
            "minecraft:entity_data",
            r#"{id:"minecraft:armor_stand",CustomName:TEXT}"#,
        ),
        (
            "minecraft:sign_text_front",
            r#"{messages:[TEXT,"","",""],color:"black",has_glowing_text:0b}"#,
        ),
        (
            "minecraft:lock",
            r#"{predicates:{"minecraft:written_book_content":{pages:{contains:[TEXT]}}}}"#,
        ),
    ];
    for (name, place) in places {
        let good = place.replace("TEXT", r#"{text:"b"}"#);
        let bad = place.replace("TEXT", "{nonsense:1}");
        assert!(kept(name, &good), "{name} {good}");
        assert!(!kept(name, &bad), "{name} {bad}");
    }
}

#[test]
fn a_selector_of_many_tags_does_not_overflow_the_stack() {
    let selector = format!(r#"{{selector:"@e[predicate={}]"}}"#, "#".repeat(60_000));
    let components = NbtCompound::new().with("minecraft:custom_name", parsed(&selector));
    assert!(codec().patch(&components).changes.added.is_empty());
}

fn parsed(text: &str) -> Nbt {
    let compound = snbt::parse(&format!("{{v:{text}}}")).unwrap();
    compound.get("v").unwrap().clone()
}
