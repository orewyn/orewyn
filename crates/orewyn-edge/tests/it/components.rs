//! Every component survives the way from save to client and back, byte for byte as vanilla
//! writes both (`tests/components/`).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use orewyn_edge::ComponentCodec;
use orewyn_model::model::RegistrySync;
use orewyn_protocol::generated::types::DataComponent;
use orewyn_protocol::{Decode, Encode, Nbt, NbtCompound, NbtList};
use serde_json::Value;

/// The components that vanilla sends and does not save.
const NOT_SAVED: [&str; 3] = [
    "creative_slot_lock",
    "additional_trade_cost",
    "map_post_processing",
];

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

fn json(file: &str) -> Value {
    let path = root().join("../../data/vanilla/26.4.1").join(file);
    let text = std::fs::read_to_string(&path).expect("run `cargo xtask extract-data`");
    serde_json::from_str(&text).unwrap()
}

/// The registries, tags and block properties as the instance reads them.
pub(crate) fn codec() -> ComponentCodec {
    let mut builtin = BTreeMap::new();
    for (name, registry) in json("reports/registries.json").as_object().unwrap() {
        let mut entries: Vec<_> = registry["entries"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(entry, v)| (v["protocol_id"].as_u64().unwrap(), entry.clone()))
            .collect();
        entries.sort();
        builtin.insert(name.clone(), entries.into_iter().map(|e| e.1).collect());
    }
    let network = json("network.json");
    let registries = network["registries"].as_object().unwrap().iter();
    let tags = network["tags"].as_object().unwrap().iter();
    let blocks = json("reports/blocks.json");
    let blocks = blocks.as_object().unwrap().iter();
    ComponentCodec::new(&RegistrySync {
        data: BTreeMap::new(),
        builtin: builtin.into_iter().collect(),
        registries: registries
            .map(|(name, e)| (name.clone(), serde_json::from_value(e.clone()).unwrap()))
            .collect(),
        tags: tags
            .map(|(name, tags)| {
                let tags = tags.as_object().unwrap().keys();
                (
                    name.clone(),
                    tags.map(|t| (t.clone(), Vec::new())).collect(),
                )
            })
            .collect(),
        block_properties: blocks
            .map(|(name, block)| {
                let properties = block["properties"].as_object();
                let names = properties.into_iter().flat_map(|p| p.keys().cloned());
                (name.clone(), names.collect())
            })
            .collect(),
    })
}

fn hex(text: &str) -> Vec<u8> {
    let digit = |i: usize| u8::from_str_radix(&text[i..i + 2], 16).unwrap();
    (0..text.len()).step_by(2).map(digit).collect()
}

/// Component name, saved compound and sent bytes of each recorded case.
fn cases() -> Vec<(String, NbtCompound, Vec<u8>)> {
    let path = root().join("tests/components/recorded.txt");
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|l| !l.starts_with('#'))
        .map(|line| {
            let mut parts = line.split(' ');
            let name = parts.next().unwrap().to_owned();
            let saved = hex(parts.next().unwrap());
            let saved = NbtCompound::decode_stored(&mut saved.as_slice()).unwrap();
            (name, saved, hex(parts.next().unwrap()))
        })
        .collect()
}

/// The entries of every compound by name: vanilla keeps them in no order.
fn sorted(nbt: &Nbt) -> String {
    match nbt {
        Nbt::Compound(c) => {
            let entries: BTreeMap<_, _> = c.iter().map(|(k, v)| (k, sorted(v))).collect();
            format!("{entries:?}")
        }
        Nbt::List(list) => format!("{:?}", list.items().iter().map(sorted).collect::<Vec<_>>()),
        other => format!("{other:?}"),
    }
}

/// Maps on the wire have no order either, so both sides are compared as decoded and saved.
#[test]
fn every_saved_component_is_sent_as_vanilla_sends_it_and_saved_again() {
    let codec = codec();
    let mut failed = Vec::new();
    for (name, saved, sent) in cases() {
        let patch = codec.patch(&saved);
        let Some(ours) = patch.changes.added.first() else {
            failed.push(format!("{name}: not read from the save"));
            continue;
        };
        let mut bytes = Vec::new();
        ours.encode(&mut bytes);
        let mut input = sent.as_slice();
        let theirs = DataComponent::decode(&mut input).unwrap();
        assert!(input.is_empty(), "{name}: vanilla's bytes are not used up");
        let back = codec.stored([&theirs], &[]);
        let back = sorted(&Nbt::Compound(back));
        let expected = sorted(&Nbt::Compound(saved));
        if back != expected {
            failed.push(format!("{name}: saved {back}, vanilla {expected}"));
        }
        if bytes.len() != sent.len() {
            failed.push(format!("{name}: sent {bytes:02x?}, vanilla {sent:02x?}"));
        } else if bytes != sent {
            // Only the order of a map may differ.
            let mut ours = bytes.as_slice();
            let ours = DataComponent::decode(&mut ours).unwrap();
            let ours = sorted(&Nbt::Compound(codec.stored([&ours], &[])));
            if ours != expected {
                failed.push(format!("{name}: sent {bytes:02x?}, vanilla {sent:02x?}"));
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
}

/// A variant that the schema gains needs a case, and with it a row in the codec.
#[test]
fn every_variant_has_a_case() {
    let schema = root().join("../../schema/java/types/components.toml");
    let schema: toml::Table = std::fs::read_to_string(schema).unwrap().parse().unwrap();
    let recorded: BTreeSet<i64> = cases()
        .iter()
        .map(|(_, _, sent)| {
            let mut input = sent.as_slice();
            i64::from(orewyn_protocol::VarInt::decode(&mut input).unwrap().0)
        })
        .collect();
    let missing: Vec<&str> = schema["union"][0]["variants"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| !recorded.contains(&v["id"].as_integer().unwrap()))
        .map(|v| v["name"].as_str().unwrap())
        .filter(|name| !NOT_SAVED.contains(name))
        .collect();
    assert!(missing.is_empty(), "no case for {missing:?}");
}

#[test]
fn a_removed_default_and_an_unknown_component_survive_what_they_can() {
    let codec = codec();
    let empty = || Nbt::Compound(NbtCompound::new());
    let saved = NbtCompound::new()
        .with("!minecraft:food", empty())
        .with("minecraft:creative_slot_lock", empty());
    let patch = codec.patch(&saved);
    assert!(
        patch.changes.added.is_empty(),
        "what vanilla does not save is not read"
    );
    let back = codec.stored([], &patch.changes.removed);
    assert_eq!(back, NbtCompound::new().with("!minecraft:food", empty()));
}

/// The server shows an item's components to other players, so a value that their client
/// cannot read is not kept.
#[test]
fn a_saved_value_of_the_wrong_shape_is_not_sent() {
    let codec = codec();
    let text = |value: &str| Nbt::String(value.to_owned());
    let list = |value| Nbt::List(NbtList::new(vec![value]).unwrap());
    let compound = |key, value| Nbt::Compound(NbtCompound::new().with(key, value));
    for (name, value) in [
        ("minecraft:intangible_projectile", Nbt::Int(1)),
        ("minecraft:dispense_behavior", text("minecraft:nothing")),
        ("minecraft:map_decorations", compound("a", Nbt::Int(1))),
        (
            "minecraft:debug_stick_state",
            compound("minecraft:nothing", text("axis")),
        ),
        ("minecraft:recipes", text("minecraft:stick")),
        (
            "minecraft:lock",
            compound("items", text("minecraft:nothing")),
        ),
        ("minecraft:container_loot", compound("seed", Nbt::Int(1))),
        (
            "minecraft:dispense_behavior",
            list(compound("type", text("minecraft:nothing"))),
        ),
        (
            "minecraft:lock",
            compound("count", compound("min", text("a"))),
        ),
        (
            "minecraft:lock",
            compound(
                "count",
                Nbt::Compound(
                    NbtCompound::new()
                        .with("min", Nbt::Int(2))
                        .with("max", Nbt::Int(1)),
                ),
            ),
        ),
        (
            "minecraft:lock",
            compound(
                "components",
                compound("minecraft:map_post_processing", Nbt::Int(1)),
            ),
        ),
        (
            "minecraft:lock",
            compound("predicates", compound("minecraft:food", Nbt::Int(1))),
        ),
    ] {
        let patch = codec.patch(&NbtCompound::new().with(name, value));
        assert!(patch.changes.added.is_empty(), "{name}");
    }
}
