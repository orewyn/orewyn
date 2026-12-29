//! What block entities and entities keep of a redstone signal.

use super::int;
use crate::wire::{Nbt, NbtCompound, encode_to_vec};

pub(super) fn output(entity: &NbtCompound) -> u8 {
    let output = int(entity.get("OutputSignal")).unwrap_or(0);
    u8::try_from(output).unwrap_or(0)
}

pub(super) fn with_output(mut entity: NbtCompound, output: u8) -> Vec<u8> {
    entity.insert("id", Nbt::String("minecraft:comparator".to_owned()));
    entity.insert("OutputSignal", Nbt::Int(output.into()));
    encode_to_vec(&entity)
}

/// The signal of a command block or cart: its `SuccessCount`, as far as redstone goes.
pub(super) fn success_count(entity: &NbtCompound) -> u8 {
    let count = int(entity.get("SuccessCount")).unwrap_or(0);
    u8::try_from(count.clamp(0, 15)).unwrap_or(0)
}
