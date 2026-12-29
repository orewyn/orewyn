//! What an item predicate asks of the components of a stack.

use orewyn_behaviour::progress::predicate::NoExternal;
use orewyn_behaviour::progress::{
    Catalogue, Fact, Id, Progress, Tags, Timestamp, Trigger, TriggerEvent,
};
use orewyn_model::wire::{Nbt, NbtCompound};
use serde_json::{Value, json};

/// Whether using an item with these components completes a criterion with this predicate.
fn passes(predicate: &Value, components: &[(&str, Nbt)]) -> bool {
    let file = json!({ "criteria": { "c": {
        "trigger": "minecraft:consume_item",
        "conditions": { "item": predicate },
    } } });
    let id = Id::parse("test:one").unwrap();
    let catalogue = Catalogue::from_json([(id, file)], &Tags::default()).unwrap();
    assert!(catalogue.unsupported().is_empty(), "{predicate}");
    let components = components.iter().cloned();
    let components = components.map(|(name, value)| (name.to_owned(), Fact::Nbt(value)));
    let stack = Fact::record([("components", Fact::record(components))]);
    let event = TriggerEvent::new(Trigger::ConsumeItem).with("item", stack);
    let outcome =
        Progress::new(&catalogue).handle(&catalogue, &event, Timestamp::utc(0), &NoExternal);
    !outcome.completed.is_empty()
}

fn compound(entries: &[(&str, Nbt)]) -> Nbt {
    let entries = entries.iter().cloned();
    Nbt::Compound(entries.fold(NbtCompound::new(), |c, (k, v)| c.with(k, v)))
}

#[test]
fn an_enchantment_has_to_be_there_within_the_levels() {
    let wanted = json!({ "predicates": { "minecraft:enchantments": [
        { "enchantments": "minecraft:silk_touch", "levels": { "min": 1 } },
    ] } });
    let held = |name: &str, level| {
        [(
            "minecraft:enchantments",
            compound(&[(name, Nbt::Int(level))]),
        )]
    };
    assert!(passes(&wanted, &held("minecraft:silk_touch", 1)));
    assert!(!passes(&wanted, &held("minecraft:silk_touch", 0)));
    assert!(!passes(&wanted, &held("minecraft:fortune", 3)));
    assert!(!passes(&wanted, &[]));
}

#[test]
fn a_component_has_to_be_there_or_be_the_same() {
    let disc = json!({ "predicates": { "minecraft:jukebox_playable": {} } });
    assert!(passes(
        &disc,
        &[("minecraft:jukebox_playable", Nbt::String("cat".into()))]
    ));
    assert!(!passes(&disc, &[]));

    let unworn = json!({ "components": { "minecraft:damage": 0 } });
    assert!(passes(&unworn, &[("minecraft:damage", Nbt::Int(0))]));
    assert!(!passes(&unworn, &[("minecraft:damage", Nbt::Int(3))]));
    assert!(!passes(&unworn, &[]));

    let named = json!({ "components": {
        "minecraft:item_name": { "translate": "block.minecraft.ominous_banner" },
    } });
    let name = |key: &str| compound(&[("translate", Nbt::String(key.into()))]);
    let ominous = name("block.minecraft.ominous_banner");
    assert!(passes(&named, &[("minecraft:item_name", ominous)]));
    let plain = name("block.minecraft.white_banner");
    assert!(!passes(&named, &[("minecraft:item_name", plain)]));
}
