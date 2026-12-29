//! What a mob's bucket item keeps, and what the mob takes back from it and from the components.

use super::super::held::CUSTOM_NAME;
use super::{decode, number};
use crate::model::appearance::{DYES, FISH, name_of};
use crate::model::{Bucketed, Metadata, MetadataValue};
use crate::wire::{Nbt, NbtCompound};

mod cube;

const DATA: &str = "minecraft:bucket_entity_data";
/// The block in a sulfur cube, which its bucket keeps as one item.
pub(crate) const CONTENT: &str = "minecraft:sulfur_cube_content";
const AXOLOTL: &str = "minecraft:axolotl/variant";
const SALMON: &str = "minecraft:salmon/size";
const PATTERN: &str = "minecraft:tropical_fish/pattern";
const BASE: &str = "minecraft:tropical_fish/base_color";
const COLOR: &str = "minecraft:tropical_fish/pattern_color";
/// What the bucket's data keeps under the entity's own key.
const KEPT: [&str; 9] = [
    "NoAI",
    "Silent",
    "NoGravity",
    "Glowing",
    "Invulnerable",
    "Health",
    "Age",
    "AgeLocked",
    "HuntingCooldown",
];

/// The number that clients see at `index`.
fn seen(metadata: &[Metadata], index: u8) -> Option<i32> {
    metadata.iter().find_map(|(i, value)| match value {
        MetadataValue::Int(n) if *i == index => Some(*n),
        _ => None,
    })
}

/// The components of the item of a bucket with `mob` in it.
pub(super) fn fill(kind: &str, mob: &Bucketed<'_>) -> NbtCompound {
    let entity = decode(mob.nbt);
    let mut out = NbtCompound::new();
    if let Some(name) = entity.get("CustomName") {
        out.insert(CUSTOM_NAME, name.clone());
    }
    let mut data = NbtCompound::new();
    for key in KEPT {
        if let Some(value) = entity.get(key) {
            data.insert(key, value.clone());
        }
    }
    let string = |v: &str| Nbt::String(v.to_owned());
    match kind {
        "axolotl" => {
            if let Some(name) = seen(mob.metadata, 18).and_then(|n| name_of(kind, "variant", n)) {
                out.insert(AXOLOTL, string(name));
            }
            data.insert("Age", Nbt::Int(mob.age));
        }
        "salmon" => {
            if let Some(name) = seen(mob.metadata, 17).and_then(|n| name_of(kind, "variant", n)) {
                out.insert(SALMON, string(name));
            }
        }
        "tropical_fish" => {
            let packed = seen(mob.metadata, 17).unwrap_or(0);
            let pattern = FISH.iter().find(|f| f.1 == packed & 0xffff);
            out.insert(PATTERN, string(pattern.map_or("kob", |f| f.0)));
            for (key, shift) in [(BASE, 16), (COLOR, 24)] {
                let dye = usize::try_from((packed >> shift) & 0xff).ok();
                let dye = dye.and_then(|n| DYES.get(n));
                out.insert(key, string(dye.copied().unwrap_or("white")));
            }
        }
        "sulfur_cube" => cube::fill(&entity, mob.age, &mut data, &mut out),
        _ => {}
    }
    if !data.is_empty() {
        out.insert(DATA, Nbt::Compound(data));
    }
    out
}

/// The entity keys of the mob in a bucket whose item has `components`, and its age.
pub(super) fn empty(kind: &str, components: &NbtCompound) -> (NbtCompound, i32) {
    let mut out = NbtCompound::new();
    if let Some(name) = components.get(CUSTOM_NAME) {
        out.insert("CustomName", name.clone());
    }
    let data = components.get(DATA).and_then(Nbt::as_compound);
    if let Some(data) = data {
        for key in KEPT {
            if let Some(value) = data.get(key) {
                out.insert(key, value.clone());
            }
        }
    }
    let string = |key: &str| components.get(key).and_then(Nbt::as_str);
    match kind {
        "axolotl" => {
            let wanted = string(AXOLOTL);
            let mut numbers = (0_i32..8).map(|n| (n, name_of(kind, "variant", n)));
            if let Some((n, _)) = numbers.find(|v| v.1.is_some() && v.1 == wanted) {
                out.insert("Variant", Nbt::Int(n));
            }
        }
        "salmon" => {
            if let Some(size) = string(SALMON) {
                out.insert("type", Nbt::String(size.to_owned()));
            }
        }
        "tropical_fish" => {
            let dye = |key: &str| DYES.iter().position(|d| Some(*d) == string(key));
            let pattern = FISH.iter().find(|f| Some(f.0) == string(PATTERN));
            let colors = [(dye(BASE), 16), (dye(COLOR), 24)];
            if pattern.is_some() || colors.iter().any(|c| c.0.is_some()) {
                let mut packed = pattern.map_or(0, |f| f.1);
                for (dye, shift) in colors {
                    packed |= i32::try_from(dye.unwrap_or(0)).unwrap_or(0) << shift;
                }
                out.insert("Variant", Nbt::Int(packed));
            }
        }
        "sulfur_cube" => return cube::empty(components, data, out),
        _ => {}
    }
    let age = data.and_then(|d| number(d, "Age")).unwrap_or(0);
    (out, age)
}
