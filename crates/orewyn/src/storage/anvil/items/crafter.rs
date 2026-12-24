//! The disabled slots of a crafter.

use crate::wire::nbt::{Nbt, NbtCompound};

/// The key under which vanilla keeps the numbers of the disabled slots.
pub(super) const DISABLED: &str = "disabled_slots";

/// One bit for each disabled slot.
pub(super) fn read_disabled(value: Option<&Nbt>) -> u16 {
    let Some(Nbt::IntArray(slots)) = value else {
        return 0;
    };
    let bits = slots.iter().filter(|s| (0..9).contains(*s));
    bits.fold(0, |mask, slot| mask | 1 << slot)
}

pub(super) fn write_disabled(c: &mut NbtCompound, block_entity: &str, disabled: u16) {
    if block_entity == "minecraft:crafter" {
        let slots = (0..9).filter(|s| disabled & 1 << s != 0).collect();
        c.insert(DISABLED, Nbt::IntArray(slots));
    }
}
