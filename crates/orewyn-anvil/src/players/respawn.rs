//! Vanilla's `respawn` compound: a player's own respawn point.

use crate::model::RespawnPoint;
use crate::wire::{Nbt, NbtCompound};

pub(super) const KEY: &str = "respawn";

pub(super) fn read(root: &NbtCompound) -> Option<RespawnPoint> {
    let respawn = root.get(KEY)?.as_compound()?;
    let Some(Nbt::IntArray(pos)) = respawn.get("pos") else {
        return None;
    };
    let float = |key| match respawn.get(key) {
        Some(Nbt::Float(v)) if v.is_finite() => *v,
        _ => 0.0,
    };
    Some(RespawnPoint {
        dimension: respawn.get("dimension")?.as_str()?.to_owned(),
        pos: pos.as_slice().try_into().ok()?,
        yaw: float("yaw"),
        pitch: float("pitch"),
        forced: respawn.get("forced") == Some(&Nbt::Byte(1)),
    })
}

pub(super) fn write(root: &mut NbtCompound, point: Option<&RespawnPoint>) {
    let Some(point) = point else {
        root.remove(KEY);
        return;
    };
    let mut out = NbtCompound::new();
    out.insert("dimension", Nbt::String(point.dimension.clone()));
    out.insert("pos", Nbt::IntArray(point.pos.to_vec()));
    out.insert("yaw", Nbt::Float(point.yaw));
    out.insert("pitch", Nbt::Float(point.pitch));
    out.insert("forced", Nbt::Byte(i8::from(point.forced)));
    root.insert(KEY, Nbt::Compound(out));
}
