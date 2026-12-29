//! The `orewyn` compound of an entity: what vanilla has no field for.

use crate::wire::{Nbt, NbtCompound, NbtList};
use orewyn_shared::world::mobs::MobAttributes;
use orewyn_shared::world::spawning::Category;
use orewyn_shared::world::{MAX_BODY_HEALTH, MobBody, SavedNatural, SavedOwner, SavedState};

use crate::convert::bad;
use crate::error::AnvilError;

fn int(c: &NbtCompound, key: &str) -> i32 {
    match c.get(key) {
        Some(Nbt::Int(v)) => *v,
        _ => 0,
    }
}

fn count(c: &NbtCompound, key: &str) -> u32 {
    u32::try_from(int(c, key)).unwrap_or_default()
}

fn double(c: &NbtCompound, key: &str) -> f64 {
    match c.get(key) {
        Some(Nbt::Double(v)) if v.is_finite() => *v,
        _ => 0.0,
    }
}

fn bytes(c: &NbtCompound, key: &str) -> Vec<u8> {
    match c.get(key) {
        Some(Nbt::ByteArray(v)) => v.iter().map(|b| b.cast_unsigned()).collect(),
        _ => Vec::new(),
    }
}

fn array(bytes: &[u8]) -> Nbt {
    Nbt::ByteArray(bytes.iter().map(|b| b.cast_signed()).collect())
}

fn whole(v: u32) -> Nbt {
    Nbt::Int(i32::try_from(v).unwrap_or(i32::MAX))
}

pub(super) fn read(c: &NbtCompound) -> SavedState {
    let natural = c.get("natural").and_then(Nbt::as_compound);
    let owner = c.get("owner").and_then(Nbt::as_compound);
    SavedState {
        data: int(c, "data"),
        steered: matches!(c.get("steered"), Some(Nbt::Byte(1))),
        synced: bytes(c, "synced"),
        natural: natural.map(|n| SavedNatural {
            size: [double(n, "width"), double(n, "height")],
            category: n
                .get("category")
                .and_then(Nbt::as_str)
                .and_then(Category::by_name),
            age: count(n, "age"),
            idle: count(n, "idle"),
        }),
        owner: owner.and_then(read_owner),
        // Those of an entity of a plugin are with its owner.
        values: bytes(owner.unwrap_or(c), "values"),
        attributes: c
            .get("attributes")
            .and_then(Nbt::as_compound)
            .and_then(read_attributes),
        changed: bytes(c, "changed"),
    }
}

fn read_attributes(c: &NbtCompound) -> Option<MobAttributes> {
    let Some(&Nbt::Float(health)) = c.get("health") else {
        return None;
    };
    let strength = match c.get("strength") {
        Some(&Nbt::Byte(v)) => u8::try_from(v).unwrap_or(0),
        _ => 0,
    };
    let attributes = MobAttributes {
        speed: double(c, "speed"),
        jump: double(c, "jump"),
        health,
        strength,
    };
    attributes.is_valid().then_some(attributes)
}

/// A plugin number uses all 32 bits, so it is stored as the same bits.
fn read_owner(c: &NbtCompound) -> Option<SavedOwner> {
    let components = match c.get("components") {
        Some(Nbt::List(list)) => list.items(),
        _ => &[],
    };
    Some(SavedOwner {
        plugin: c.get("plugin")?.as_str()?.to_owned(),
        number: int(c, "number").cast_unsigned(),
        components: components
            .iter()
            .filter_map(Nbt::as_compound)
            .filter_map(|c| {
                let name = c.get("name")?.as_str()?.to_owned();
                Some((name, count(c, "version"), bytes(c, "row")))
            })
            .collect(),
        body: c.get("body").and_then(Nbt::as_compound).and_then(read_body),
    })
}

fn read_body(c: &NbtCompound) -> Option<MobBody> {
    let Some(&Nbt::Float(health)) = c.get("health") else {
        return None;
    };
    (health.is_finite() && health > 0.0).then(|| MobBody {
        health: health.min(MAX_BODY_HEALTH),
        loot: c
            .get("loot")
            .and_then(Nbt::as_str)
            .unwrap_or_default()
            .to_owned(),
    })
}

pub(super) fn write(state: &SavedState, what: &str) -> Result<NbtCompound, AnvilError> {
    let mut out = NbtCompound::new();
    if state.data != 0 {
        out.insert("data", Nbt::Int(state.data));
    }
    if state.steered {
        out.insert("steered", Nbt::Byte(1));
    }
    if !state.synced.is_empty() {
        out.insert("synced", array(&state.synced));
    }
    if let Some(natural) = &state.natural {
        let [width, height] = natural.size;
        let mut n = NbtCompound::new()
            .with("width", Nbt::Double(width))
            .with("height", Nbt::Double(height))
            .with("age", whole(natural.age))
            .with("idle", whole(natural.idle));
        if let Some(category) = natural.category {
            n.insert("category", Nbt::String(category.name().to_owned()));
        }
        out.insert("natural", Nbt::Compound(n));
    }
    if let Some(a) = state.attributes {
        let attributes = NbtCompound::new()
            .with("speed", Nbt::Double(a.speed))
            .with("jump", Nbt::Double(a.jump))
            .with("health", Nbt::Float(a.health))
            .with("strength", Nbt::Byte(a.strength.cast_signed()));
        out.insert("attributes", Nbt::Compound(attributes));
    }
    if !state.changed.is_empty() {
        out.insert("changed", array(&state.changed));
    }
    if let Some(owner) = &state.owner {
        let components = owner.components.iter().map(|(name, version, row)| {
            Nbt::Compound(
                NbtCompound::new()
                    .with("name", Nbt::String(name.clone()))
                    .with("version", whole(*version))
                    .with("row", array(row)),
            )
        });
        let list = NbtList::new(components.collect()).map_err(|e| bad(what, e.to_string()))?;
        let mut plugin = NbtCompound::new()
            .with("plugin", Nbt::String(owner.plugin.clone()))
            .with("number", Nbt::Int(owner.number.cast_signed()))
            .with("components", Nbt::List(list));
        if !state.values.is_empty() {
            plugin.insert("values", array(&state.values));
        }
        if let Some(body) = &owner.body {
            let body = NbtCompound::new()
                .with("health", Nbt::Float(body.health))
                .with("loot", Nbt::String(body.loot.clone()));
            plugin.insert("body", Nbt::Compound(body));
        }
        out.insert("owner", Nbt::Compound(plugin));
    } else if !state.values.is_empty() {
        out.insert("values", array(&state.values));
    }
    Ok(out)
}
