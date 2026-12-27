//! The experience bar in the player data.

use crate::model::Experience;
use crate::wire::{Nbt, NbtCompound};

/// The keys of vanilla. A value that is not one of a bar counts as zero.
pub(super) fn read_experience(root: &NbtCompound) -> Experience {
    let int = |key| match root.get(key) {
        Some(Nbt::Int(v)) => u32::try_from(*v).unwrap_or(0),
        _ => 0,
    };
    let progress = match root.get("XpP") {
        Some(Nbt::Float(v)) if (0.0..=1.0).contains(v) => *v,
        _ => 0.0,
    };
    Experience {
        level: int("XpLevel"),
        progress,
        total: int("XpTotal"),
        enchantment_seed: match root.get("XpSeed") {
            Some(Nbt::Int(v)) => *v,
            _ => 0,
        },
    }
}

pub(super) fn write_experience(root: &mut NbtCompound, experience: Experience) {
    let int = |v| Nbt::Int(i32::try_from(v).unwrap_or(i32::MAX));
    root.insert("XpLevel", int(experience.level));
    root.insert("XpP", Nbt::Float(experience.progress));
    root.insert("XpTotal", int(experience.total));
    root.insert("XpSeed", Nbt::Int(experience.enchantment_seed));
}
