//! The fire, air and cold of a player, in the keys that vanilla's `Entity` writes.

use crate::model::SavedExposure;
use crate::wire::{Nbt, NbtCompound};

pub(super) fn read_exposure(root: &NbtCompound) -> SavedExposure {
    let new = SavedExposure::default();
    let short = |key, or| match root.get(key) {
        Some(Nbt::Short(v)) => i32::from(*v),
        _ => or,
    };
    let frozen = match root.get("TicksFrozen") {
        Some(Nbt::Int(v)) => *v,
        _ => new.frozen,
    };
    SavedExposure {
        air: short("Air", new.air).clamp(-20, new.air),
        fire: short("Fire", new.fire).max(new.fire),
        frozen: frozen.clamp(0, 140),
    }
}

pub(super) fn write_exposure(root: &mut NbtCompound, exposure: SavedExposure) {
    let short = |v: i32| Nbt::Short(i16::try_from(v).unwrap_or(i16::MAX));
    root.insert("Air", short(exposure.air));
    root.insert("Fire", short(exposure.fire));
    root.insert("TicksFrozen", Nbt::Int(exposure.frozen));
}
