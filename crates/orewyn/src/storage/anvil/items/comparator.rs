//! The block entity of a comparator, which keeps its output.

use super::int;
use crate::protocol::{Encode as _, Nbt, NbtCompound};

pub(super) fn output(entity: &NbtCompound) -> u8 {
    let output = int(entity.get("OutputSignal")).unwrap_or(0);
    u8::try_from(output).unwrap_or(0)
}

pub(super) fn with_output(mut entity: NbtCompound, output: u8) -> Vec<u8> {
    entity.insert("id", Nbt::String("minecraft:comparator".to_owned()));
    entity.insert("OutputSignal", Nbt::Int(output.into()));
    let mut out = Vec::new();
    entity.encode(&mut out);
    out
}
