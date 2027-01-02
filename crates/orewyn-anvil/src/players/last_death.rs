//! Vanilla's `LastDeathLocation` compound.

use crate::model::BlockPlace;
use crate::wire::{Nbt, NbtCompound};

pub(super) const KEY: &str = "LastDeathLocation";

pub(super) fn read(root: &NbtCompound) -> Option<BlockPlace> {
    let at = root.get(KEY)?.as_compound()?;
    let Some(Nbt::IntArray(pos)) = at.get("pos") else {
        return None;
    };
    Some(BlockPlace {
        dimension: at.get("dimension")?.as_str()?.to_owned(),
        pos: pos.as_slice().try_into().ok()?,
    })
}

pub(super) fn write(root: &mut NbtCompound, at: Option<&BlockPlace>) {
    let Some(at) = at else {
        root.remove(KEY);
        return;
    };
    let mut out = NbtCompound::new();
    out.insert("dimension", Nbt::String(at.dimension.clone()));
    out.insert("pos", Nbt::IntArray(at.pos.to_vec()));
    root.insert(KEY, Nbt::Compound(out));
}
