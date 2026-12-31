//! What the mob of a bucket takes back from the item and its components.

use super::super::held::CUSTOM_NAME;
use super::number;
use crate::model::appearance::{DYES, FISH, name_of};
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
