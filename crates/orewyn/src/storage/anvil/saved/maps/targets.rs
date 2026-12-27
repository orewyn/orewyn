//! The `minecraft:map_decorations` component: markers that an item brings to its map.

use crate::model::item::MapTarget;
use crate::wire::{Nbt, NbtCompound};

const DECORATIONS: &str = "minecraft:map_decorations";

fn float(value: Option<&Nbt>) -> Option<f64> {
    match value? {
        Nbt::Double(v) => Some(*v),
        Nbt::Float(v) => Some(f64::from(*v)),
        _ => None,
    }
}

pub(super) fn of(components: &NbtCompound) -> Vec<MapTarget> {
    let Some(decorations) = components.get(DECORATIONS).and_then(Nbt::as_compound) else {
        return Vec::new();
    };
    let target = |(key, value): (&str, &Nbt)| {
        let entry = value.as_compound()?;
        #[allow(clippy::cast_possible_truncation, reason = "vanilla reads a float")]
        let rotation = float(entry.get("rotation"))? as f32;
        Some(MapTarget {
            key: key.to_owned(),
            kind: entry.get("type")?.as_str()?.to_owned(),
            x: float(entry.get("x"))?,
            z: float(entry.get("z"))?,
            rotation,
        })
    };
    decorations.iter().filter_map(target).collect()
}
