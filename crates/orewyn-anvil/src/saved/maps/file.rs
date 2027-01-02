//! The `data` compound of `maps/<id>.dat`, as vanilla's `MapItemSavedData` codec writes it.

use std::path::Path;

use crate::crafting::number;
use crate::error::AnvilError;
use crate::model::map::{MAX_SCALE, MapBanner, MapData, MapFrame, SIDE};
use crate::tag::list;
use crate::wire::{Nbt, NbtCompound, decode_exact, encode_to_vec};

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

fn banner(value: &Nbt) -> Option<MapBanner> {
    let banner = value.as_compound()?;
    let Some(Nbt::IntArray(pos)) = banner.get("pos") else {
        return None;
    };
    let color = banner.get("color").and_then(Nbt::as_str);
    Some(MapBanner {
        pos: pos.as_slice().try_into().ok()?,
        color: color.unwrap_or("white").into(),
        name: banner.get("name").map(encode_to_vec),
    })
}

fn saved_banner(banner: &MapBanner) -> Nbt {
    let compound = NbtCompound::new()
        .with("color", Nbt::String(banner.color.clone()))
        .with("pos", Nbt::IntArray(banner.pos.to_vec()));
    let name = banner.name.as_deref();
    let name = name.and_then(|n| decode_exact::<Nbt>(n).ok());
    Nbt::Compound(match name {
        Some(name) => compound.with("name", name),
        None => compound,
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
        banners: match data.get("banners") {
            Some(Nbt::List(banners)) => banners.items().iter().filter_map(banner).collect(),
            _ => Vec::new(),
        },
    })
}

/// The list `key` of the file as `read` gives it: the entries of `old` that `read` does
/// not understand stay, such as those of an older data version.
fn keeping<T>(
    old: Option<&NbtCompound>,
    key: &str,
    read: impl Fn(&Nbt) -> Option<T>,
    known: impl Iterator<Item = Nbt>,
) -> Nbt {
    let unread = match old.and_then(|o| o.get(key)) {
        Some(Nbt::List(old)) => old.items(),
        _ => &[],
    };
    let unread = unread.iter().filter(|v| read(v).is_none()).cloned();
    list(known.chain(unread).collect())
}

pub(super) fn encode(
    map: &MapData,
    dimension: &str,
    old: Option<&NbtCompound>,
) -> Vec<(&'static str, Nbt)> {
    let frames = map.frames.iter().map(|f| {
        let compound = NbtCompound::new()
            .with("entity_id", Nbt::Int(f.entity))
            .with("pos", Nbt::IntArray(f.pos.to_vec()))
            .with("rotation", Nbt::Int(f.rotation));
        Nbt::Compound(compound)
    });
    let colors = map.colors.iter().map(|c| c.cast_signed()).collect();
    vec![
        ("dimension", Nbt::String(dimension.to_owned())),
        ("xCenter", Nbt::Int(map.center[0])),
        ("zCenter", Nbt::Int(map.center[1])),
        ("scale", Nbt::Byte(map.scale.cast_signed())),
        ("trackingPosition", byte(map.tracking)),
        ("unlimitedTracking", byte(map.unlimited)),
        ("locked", byte(map.locked)),
        ("colors", Nbt::ByteArray(colors)),
        (
            "banners",
            keeping(old, "banners", banner, map.banners.iter().map(saved_banner)),
        ),
        ("frames", keeping(old, "frames", frame, frames)),
    ]
}
