//! The fire, air and fall of a mob, in the keys that vanilla's `Entity` writes. They go into
//! the NBT that the entity keeps, so every world format has them.

use orewyn_model::wire::{Nbt, NbtCompound, encode_to_vec};

use crate::kernel::combat::{DROWNS_AT, Exposure, MAX_AIR};

const FIRE: &str = "Fire";
const AIR: &str = "Air";
const FALL: &str = "fall_distance";
/// What vanilla stores for a mob that does not burn.
const NOT_BURNING: i32 = -1;

/// Puts what a mob carries into its `nbt`. A value at its default is left out, unless the NBT
/// has the key already or the mob is a diver, whose air is always saved.
pub(super) fn write(exposure: &Exposure, nbt: &mut Vec<u8>) {
    let burns = exposure.fire > 0;
    // Only a diver holds more than a player.
    let breathes = exposure.air < exposure.max_air || exposure.max_air > MAX_AIR;
    let falls = exposure.fallen > 0.0;
    if nbt.is_empty() && !(burns || breathes || falls) {
        return;
    }
    let mut root = NbtCompound::decode_stored(&mut nbt.as_slice()).unwrap_or_default();
    let short = |v: i32| Nbt::Short(i16::try_from(v).unwrap_or(i16::MAX));
    if burns || root.get(FIRE).is_some() {
        root.insert(FIRE, short(exposure.fire.max(NOT_BURNING)));
    }
    // An axolotl of another program holds more air than the running world counts.
    let most = exposure.max_air;
    let holds_more = matches!(root.get(AIR), Some(Nbt::Short(v)) if i32::from(*v) > most);
    if breathes || root.get(AIR).is_some() && !holds_more {
        root.insert(AIR, short(exposure.air));
    }
    if falls || root.get(FALL).is_some() {
        root.insert(FALL, Nbt::Double(exposure.fallen));
    }
    *nbt = encode_to_vec(&root);
}

/// Takes up what the stored `nbt` of a mob says it carries, on the air scale of its type.
pub(super) fn read(mut nbt: &[u8], exposure: &mut Exposure) {
    exposure.fire = NOT_BURNING;
    if nbt.is_empty() {
        return;
    }
    let root = NbtCompound::decode_stored(&mut nbt).unwrap_or_default();
    if let Some(Nbt::Short(fire)) = root.get(FIRE) {
        exposure.fire = i32::from(*fire).max(NOT_BURNING);
    }
    if let Some(Nbt::Short(air)) = root.get(AIR) {
        exposure.air = i32::from(*air).clamp(DROWNS_AT, exposure.max_air);
    }
    if let Some(Nbt::Double(fallen)) = root.get(FALL) {
        exposure.fallen = if fallen.is_finite() {
            fallen.max(0.0)
        } else {
            0.0
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read_back(nbt: &[u8], most: i32) -> Exposure {
        let mut exposure = Exposure::holding(most);
        read(nbt, &mut exposure);
        exposure
    }

    #[test]
    fn what_a_mob_carries_is_read_as_it_was_written() {
        let mut carried = Exposure::default();
        (carried.fire, carried.air, carried.fallen) = (90, 12, 4.5);
        let mut nbt = Vec::new();
        write(&carried, &mut nbt);
        let read = read_back(&nbt, MAX_AIR);
        assert_eq!((read.fire, read.air), (90, 12));
        assert!((read.fallen - 4.5).abs() < f64::EPSILON);
    }

    #[test]
    fn a_mob_that_carries_nothing_gets_no_nbt_and_an_axolotl_keeps_its_air() {
        let mut nbt = Vec::new();
        write(&Exposure::default(), &mut nbt);
        assert!(nbt.is_empty());
        let axolotl = NbtCompound::new().with(AIR, Nbt::Short(6_000));
        nbt = encode_to_vec(&axolotl);
        write(&read_back(&nbt, MAX_AIR), &mut nbt);
        let kept = NbtCompound::decode_stored(&mut nbt.as_slice()).unwrap_or_default();
        assert_eq!(kept.get(AIR), Some(&Nbt::Short(6_000)));
    }
}
