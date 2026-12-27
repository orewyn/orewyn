//! The powers and levels of a beacon's block entity, under vanilla's keys.

use crate::model::Effect;
use crate::model::item::BeaconData;
use crate::wire::{Nbt, NbtCompound};

/// The block entity type of a beacon.
pub(super) const ID: &str = "minecraft:beacon";

const LEVELS: &str = "Levels";
const PRIMARY: &str = "primary_effect";
const SECONDARY: &str = "secondary_effect";

/// What a beacon keeps, if `c` is one.
pub(super) fn read(c: &NbtCompound) -> Option<BeaconData> {
    if !matches!(c.get("id"), Some(Nbt::String(id)) if id == ID) {
        return None;
    }
    let effect = |key: &str| match c.get(key) {
        Some(Nbt::String(name)) => Effect::from_name(name),
        _ => None,
    };
    Some(BeaconData {
        levels: u8::try_from(super::int(c.get(LEVELS)).unwrap_or(0)).unwrap_or(0),
        primary: effect(PRIMARY),
        secondary: effect(SECONDARY),
    })
}

/// Writes a beacon's powers and levels into `c`; a power that it has not is left out.
pub(super) fn write(c: &mut NbtCompound, data: BeaconData) {
    c.insert(LEVELS, Nbt::Int(data.levels.into()));
    for (key, effect) in [(PRIMARY, data.primary), (SECONDARY, data.secondary)] {
        match effect {
            Some(e) => c.insert(key, Nbt::String(format!("minecraft:{}", e.name()))),
            None => {
                c.remove(key);
            }
        }
    }
}
