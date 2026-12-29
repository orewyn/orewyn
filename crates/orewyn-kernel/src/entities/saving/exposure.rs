//! The fire, air and fall of a mob, in the keys that vanilla's `Entity` writes. They go into
//! the NBT that the entity keeps, so every world format has them.

use orewyn_model::wire::{Nbt, NbtCompound, encode_to_vec};

use crate::kernel::combat::{Exposure, MAX_AIR};

const FIRE: &str = "Fire";
const AIR: &str = "Air";
const FALL: &str = "fall_distance";
/// What vanilla stores for a mob that does not burn, and the air at which it drowns.
const NOT_BURNING: i32 = -1;
const DROWNS_AT: i32 = -20;

/// Puts what a mob carries into its `nbt`. A value at its default is left out, unless the NBT
/// has the key already.
pub(super) fn write(exposure: &Exposure, nbt: &mut Vec<u8>) {
    let burns = exposure.fire > 0;
    let breathless = exposure.air < MAX_AIR;
    let falls = exposure.fallen > 0.0;
    if nbt.is_empty() && !(burns || breathless || falls) {
        return;
    }
    let mut root = NbtCompound::decode_stored(&mut nbt.as_slice()).unwrap_or_default();
    let short = |v: i32| Nbt::Short(i16::try_from(v).unwrap_or(i16::MAX));
    if burns || root.get(FIRE).is_some() {
        root.insert(FIRE, short(exposure.fire.max(NOT_BURNING)));
    }
    // A dolphin of another program holds more air than the running world counts.
    let holds_more = matches!(root.get(AIR), Some(Nbt::Short(v)) if i32::from(*v) > MAX_AIR);
    if breathless || root.get(AIR).is_some() && !holds_more {
        root.insert(AIR, short(exposure.air));
    }
    if falls || root.get(FALL).is_some() {
        root.insert(FALL, Nbt::Double(exposure.fallen));
    }
    *nbt = encode_to_vec(&root);
}

/// What the stored `nbt` of a mob says it carries.
pub(super) fn read(mut nbt: &[u8]) -> Exposure {
    let mut exposure = Exposure {
        fire: NOT_BURNING,
        ..Exposure::default()
    };
    if nbt.is_empty() {
        return exposure;
    }
    let root = NbtCompound::decode_stored(&mut nbt).unwrap_or_default();
    if let Some(Nbt::Short(fire)) = root.get(FIRE) {
        exposure.fire = i32::from(*fire).max(NOT_BURNING);
    }
    if let Some(Nbt::Short(air)) = root.get(AIR) {
        exposure.air = i32::from(*air).clamp(DROWNS_AT, MAX_AIR);
    }
    if let Some(Nbt::Double(fallen)) = root.get(FALL) {
        exposure.fallen = if fallen.is_finite() {
            fallen.max(0.0)
        } else {
            0.0
        };
    }
    exposure
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_mob_carries_is_read_as_it_was_written() {
        let mut carried = Exposure::default();
        (carried.fire, carried.air, carried.fallen) = (90, 12, 4.5);
        let mut nbt = Vec::new();
        write(&carried, &mut nbt);
        let read = read(&nbt);
        assert_eq!((read.fire, read.air), (90, 12));
        assert!((read.fallen - 4.5).abs() < f64::EPSILON);
    }

    #[test]
    fn a_mob_that_carries_nothing_gets_no_nbt_and_a_diver_keeps_its_air() {
        let mut nbt = Vec::new();
        write(&Exposure::default(), &mut nbt);
        assert!(nbt.is_empty());
        let dolphin = NbtCompound::new().with(AIR, Nbt::Short(4_800));
        nbt = encode_to_vec(&dolphin);
        write(&read(&nbt), &mut nbt);
        let kept = NbtCompound::decode_stored(&mut nbt.as_slice()).unwrap_or_default();
        assert_eq!(kept.get(AIR), Some(&Nbt::Short(4_800)));
    }
}
