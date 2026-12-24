//! The hunger of a player, in the keys that vanilla's `FoodData` writes.

use crate::model::SavedFood;
use crate::wire::{Nbt, NbtCompound};

pub(super) fn read_food(root: &NbtCompound) -> SavedFood {
    let new = SavedFood::default();
    let int = |key, or| match root.get(key) {
        Some(Nbt::Int(v)) => u32::try_from(*v).unwrap_or(or),
        _ => or,
    };
    let float = |key, or: f32, most| match root.get(key) {
        Some(Nbt::Float(v)) if v.is_finite() => v.clamp(0.0, most),
        _ => or,
    };
    SavedFood {
        level: int("foodLevel", new.level).min(20),
        saturation: float("foodSaturationLevel", new.saturation, 20.0),
        exhaustion: float("foodExhaustionLevel", new.exhaustion, 40.0),
        timer: int("foodTickTimer", new.timer),
    }
}

pub(super) fn write_food(root: &mut NbtCompound, food: SavedFood) {
    let int = |v: u32| Nbt::Int(i32::try_from(v).unwrap_or(i32::MAX));
    root.insert("foodLevel", int(food.level));
    root.insert("foodSaturationLevel", Nbt::Float(food.saturation));
    root.insert("foodExhaustionLevel", Nbt::Float(food.exhaustion));
    root.insert("foodTickTimer", int(food.timer));
}
