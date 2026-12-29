//! What the bucket of a sulfur cube keeps: its block, and its age under vanilla's own keys.

use super::super::number;
use super::CONTENT;
use crate::model::item::KEPT_CHANCE;
use crate::wire::{Nbt, NbtCompound};

/// Adds to the components `out` and the entity data `data` what a cube keeps.
pub(super) fn fill(entity: &NbtCompound, age: i32, data: &mut NbtCompound, out: &mut NbtCompound) {
    let equipment = entity.get("equipment").and_then(Nbt::as_compound);
    if let Some(block) = equipment.and_then(|e| e.get("body")) {
        out.insert(CONTENT, block.clone());
    }
    data.remove("Age");
    let locked = data.remove("AgeLocked").unwrap_or(Nbt::Byte(0));
    data.insert("age", Nbt::Int(age));
    data.insert("age_locked", locked);
}

/// The entity keys and the age of the cube in a bucket, whose other keys are in `out`.
pub(super) fn empty(
    components: &NbtCompound,
    data: Option<&NbtCompound>,
    mut out: NbtCompound,
) -> (NbtCompound, i32) {
    let age = data.and_then(|d| number(d, "age")).unwrap_or(0);
    out.remove("Age");
    out.remove("AgeLocked");
    if let Some(locked) = data.and_then(|d| d.get("age_locked")) {
        out.insert("AgeLocked", locked.clone());
    }
    // A grown cube is of size 2, which is saved as one less.
    out.insert("Size", Nbt::Int((age >= 0).into()));
    if let Some(block) = components.get(CONTENT) {
        let body = |v| NbtCompound::new().with("body", v);
        out.insert("equipment", Nbt::Compound(body(block.clone())));
        // It drops whole when the cube dies.
        let kept = body(Nbt::Float(KEPT_CHANCE));
        out.insert("drop_chances", Nbt::Compound(kept));
    }
    (out, age)
}
