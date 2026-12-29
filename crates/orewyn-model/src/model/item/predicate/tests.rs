//! Predicates over made-up data.

use crate::wire::{Nbt, NbtCompound, nbt::snbt};

use super::{ComponentRefusal, ItemPredicate, ItemView, PredicateData};

struct Data;

fn compound(text: &str) -> NbtCompound {
    snbt::parse(text).unwrap_or_default()
}

impl PredicateData for Data {
    fn exists(&self, _: &str, name: &str) -> bool {
        !name.ends_with("nope")
    }

    fn tag(&self, _: &str, tag: &str) -> Option<Vec<String>> {
        (tag == "minecraft:swords").then(|| vec!["minecraft:diamond_sword".to_owned()])
    }

    fn defaults(&self, item: &str) -> Option<NbtCompound> {
        Some(compound(match item {
            "minecraft:diamond_sword" => {
                "{\"minecraft:max_damage\":1561,\"minecraft:damage\":0,\"minecraft:max_stack_size\":1}"
            }
            _ => "{\"minecraft:max_stack_size\":64}",
        }))
    }

    fn component(&self, _: &str, value: &Nbt) -> Result<Nbt, ComponentRefusal> {
        Ok(value.clone())
    }

    fn potion_effects(&self, _: &str) -> Vec<Nbt> {
        vec![Nbt::Compound(compound(
            "{id:\"minecraft:speed\",duration:3600}",
        ))]
    }
}

fn matches(predicate: &str, item: &str, changes: &str) -> bool {
    let predicate = ItemPredicate::parse(predicate, &Data);
    let item = ItemView::new(item, 3, &compound(changes), &Data);
    predicate.is_ok_and(|p| p.matches(&item, &Data))
}

#[test]
fn a_predicate_sees_the_defaults_of_the_item() {
    let sword = "minecraft:diamond_sword";
    assert!(matches(
        "#swords[max_stack_size=1,damage~{durability:{min:1561}}]",
        sword,
        "{}"
    ));
    assert!(matches("*[max_damage]", sword, "{}"));
    assert!(!matches(
        "*[max_damage]",
        sword,
        "{\"!minecraft:max_damage\":{}}"
    ));
    assert!(matches(
        "*[!max_damage|count=3,count~{max:3}]",
        "minecraft:stick",
        "{}"
    ));
}

#[test]
fn sub_predicates_test_the_parts_of_a_component() {
    let stick = "minecraft:stick";
    let held = "{\"minecraft:enchantments\":{\"minecraft:sharpness\":3},\
        \"minecraft:container\":[{slot:0,item:{id:\"minecraft:stick\",count:2}}],\
        \"minecraft:potion_contents\":{potion:\"minecraft:swiftness\"}}";
    assert!(matches(
        "stick[enchantments~[{levels:{min:3}}]]",
        stick,
        held
    ));
    assert!(!matches(
        "stick[enchantments~[{enchantments:\"smite\"}]]",
        stick,
        held
    ));
    assert!(matches(
        "stick[container~{items:{size:1,contains:[{items:\"stick\",count:2}]}}]",
        stick,
        held
    ));
    assert!(matches(
        "stick[potion_contents~{effects:{contains:[{\"speed\":{duration:{min:1}}}]}}]",
        stick,
        held
    ));
    assert!(!matches("stick[trim~{}]", stick, held));
}

#[test]
fn unsigned_bytes_and_custom_data_in_a_string_are_read() {
    let held = "{\"minecraft:custom_data\":{a:1},\
        \"minecraft:fireworks\":{flight_duration:-56b},\
        \"minecraft:potion_contents\":{custom_effects:[{id:\"speed\",amplifier:-56b}]}}";
    for predicate in [
        "stick[custom_data='{a:1}',custom_data~'{a:1}']",
        "stick[fireworks~{flight_duration:200}]",
        "stick[potion_contents~{effects:{contains:[{speed:{amplifier:200}}]}}]",
    ] {
        assert!(matches(predicate, "minecraft:stick", held), "{predicate}");
    }
}

#[test]
fn what_vanilla_refuses_is_refused() {
    for wrong in [
        "nope",
        "#nope",
        "stick[nope]",
        "stick[count=1,]",
        "stick[count=1",
        "stick[]x",
    ] {
        assert!(ItemPredicate::parse(wrong, &Data).is_err(), "{wrong}");
    }
}
