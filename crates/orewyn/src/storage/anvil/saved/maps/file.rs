//! The `data` compound of `maps/<id>.dat`, as vanilla's `MapItemSavedData` codec writes it.

use std::path::Path;

use crate::model::map::{MAX_SCALE, MapData, MapFrame, SIDE};
use crate::storage::anvil::crafting::{list, number};
use crate::storage::anvil::error::AnvilError;
use crate::wire::{Nbt, NbtCompound};

use super::super::{byte, invalid};

fn flag(data: &NbtCompound, key: &str, default: bool) -> bool {
    number(data.get(key)).map_or(default, |v| v != 0)
}

fn frame(value: &Nbt) -> Option<MapFrame> {
    let frame = value.as_compound()?;
    let Some(Nbt::IntArray(pos)) = frame.get("pos") else {
        return None;
    };
    Some(MapFrame {
        pos: pos.as_slice().try_into().ok()?,
        rotation: number(frame.get("rotation"))?,
        entity: number(frame.get("entity_id"))?,
    })
}

pub(super) fn decode(path: &Path, data: &NbtCompound) -> Result<MapData, AnvilError> {
    let int = |key| number(data.get(key)).ok_or_else(|| invalid(path, key));
    let dimension = data.get("dimension").and_then(Nbt::as_str);
    let Some(Nbt::ByteArray(colors)) = data.get("colors") else {
        return Err(invalid(path, "colors"));
    };
    if colors.len() != SIDE * SIDE {
        return Err(invalid(path, "colors"));
    }
    let scale = number(data.get("scale")).unwrap_or(0);
    let frames = match data.get("frames") {
        Some(Nbt::List(frames)) => frames.items().iter().filter_map(frame).collect(),
        _ => Vec::new(),
    };
    Ok(MapData {
        dimension: dimension.ok_or_else(|| invalid(path, "dimension"))?.into(),
        center: [int("xCenter")?, int("zCenter")?],
        scale: u8::try_from(scale.clamp(0, MAX_SCALE.into())).unwrap_or(0),
        tracking: flag(data, "trackingPosition", true),
        unlimited: flag(data, "unlimitedTracking", false),
        locked: flag(data, "locked", false),
        colors: colors.iter().map(|c| c.cast_unsigned()).collect(),
        frames,
        banners: data
            .get("banners")
            .filter(|b| **b != list(Vec::new()))
            .cloned(),
    })
}

pub(super) fn encode(map: &MapData) -> Vec<(&'static str, Nbt)> {
    let frames = map.frames.iter().map(|f| {
        let compound = NbtCompound::new()
            .with("entity_id", Nbt::Int(f.entity))
            .with("pos", Nbt::IntArray(f.pos.to_vec()))
            .with("rotation", Nbt::Int(f.rotation));
        Nbt::Compound(compound)
    });
    let colors = map.colors.iter().map(|c| c.cast_signed()).collect();
    let empty = || list(Vec::new());
    vec![
        ("dimension", Nbt::String(map.dimension.clone())),
        ("xCenter", Nbt::Int(map.center[0])),
        ("zCenter", Nbt::Int(map.center[1])),
        ("scale", Nbt::Byte(map.scale.cast_signed())),
        ("trackingPosition", byte(map.tracking)),
        ("unlimitedTracking", byte(map.unlimited)),
        ("locked", byte(map.locked)),
        ("colors", Nbt::ByteArray(colors)),
        ("banners", map.banners.clone().unwrap_or_else(empty)),
        ("frames", list(frames.collect())),
    ]
}
