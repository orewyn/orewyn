//! The keys of a brewing stand.

use crate::model::item::{BrewingTimes, ContainerData};
use crate::wire::{Nbt, NbtCompound};

use super::int;

pub(super) const STAND: &str = "minecraft:brewing_stand";
const BREW_TIME: &str = "BrewTime";
const TOTAL_BREW_TIME: &str = "total_brew_time";
const FUEL: &str = "Fuel";
const TOTAL_FUEL: &str = "total_fuel";
const SPEED: &str = "speed_multiplier";

pub(super) fn read(c: &NbtCompound) -> BrewingTimes {
    let stand = c.get("id").and_then(Nbt::as_str) == Some(STAND);
    let get = |key: &str| {
        // Vanilla's `loadAdditional` has other defaults than a new stand for the wholes.
        let fallback = match key {
            TOTAL_BREW_TIME if stand => 400,
            TOTAL_FUEL if stand => 20,
            _ => 0,
        };
        u16::try_from(int(c.get(key)).unwrap_or(fallback)).unwrap_or(0)
    };
    BrewingTimes {
        brew_time: get(BREW_TIME),
        total_brew_time: get(TOTAL_BREW_TIME),
        fuel: get(FUEL),
        total_fuel: get(TOTAL_FUEL),
    }
}

pub(super) fn write(c: &mut NbtCompound, block_entity: &str, data: &ContainerData) {
    if block_entity != STAND {
        return;
    }
    let t = data.brewing;
    for (key, value) in [
        (BREW_TIME, t.brew_time),
        (TOTAL_BREW_TIME, t.total_brew_time),
        (FUEL, t.fuel),
        (TOTAL_FUEL, t.total_fuel),
    ] {
        c.insert(key, Nbt::Int(value.into()));
    }
    // ponytail: vanilla's fuels all brew at speed 1; upgrade path: keep the fuel's speed.
    if c.get(SPEED).is_none() {
        c.insert(SPEED, Nbt::Float(1.0));
    }
}
