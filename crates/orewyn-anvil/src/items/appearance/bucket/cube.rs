//! What a sulfur cube takes back from its bucket: its block and its age.

use super::super::number;
use super::CONTENT;
use crate::model::item::KEPT_CHANCE;
use crate::wire::{Nbt, NbtCompound};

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
