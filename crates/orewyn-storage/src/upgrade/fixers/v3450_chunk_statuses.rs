//! 3450: the statuses `liquid_carvers` and `heightmaps` are gone.

use crate::wire::{Nbt, NbtCompound};

use crate::storage::upgrade::block_entities::util::ensure_namespaced;
use crate::storage::upgrade::fixer::{FixError, Fixer};
use crate::storage::upgrade::nbt::child;

pub(crate) const FIXER: Fixer = Fixer {
    chunk: Some(chunk),
    ..Fixer::new(3450, "remap old chunk statuses")
};

fn remap(c: &mut NbtCompound, key: &str) {
    let new = match c
        .get(key)
        .and_then(Nbt::as_str)
        .map(ensure_namespaced)
        .as_deref()
    {
        Some("minecraft:liquid_carvers") => "minecraft:carvers",
        Some("minecraft:heightmaps") => "minecraft:spawn",
        _ => return,
    };
    c.insert(key, Nbt::String(new.to_owned()));
}

fn chunk(chunk: &mut NbtCompound) -> Result<(), FixError> {
    remap(chunk, "Status");
    child(chunk, "below_zero_retrogen", |r| {
        remap(r, "target_status");
        Ok(())
    })
}
