//! Vanilla's `locator_bar_icon` of a player: the style and colour of its waypoint.

use crate::model::{DEFAULT_WAYPOINT_STYLE, WaypointIcon};
use crate::wire::{Nbt, NbtCompound};

/// Vanilla's `locator_bar_icon`, which it writes only when it was changed.
const ICON: &str = "locator_bar_icon";

pub(super) fn read_icon(root: &NbtCompound) -> WaypointIcon {
    let Some(icon) = root.get(ICON).and_then(Nbt::as_compound) else {
        return WaypointIcon::default();
    };
    let style = icon.get("style").and_then(Nbt::as_str);
    WaypointIcon {
        style: style.unwrap_or(DEFAULT_WAYPOINT_STYLE).to_owned(),
        color: match icon.get("color") {
            Some(Nbt::Int(c)) => Some(c.cast_unsigned() & 0x00ff_ffff),
            _ => None,
        },
    }
}

pub(super) fn write_icon(root: &mut NbtCompound, icon: &WaypointIcon) {
    if *icon == WaypointIcon::default() {
        root.remove(ICON);
        return;
    }
    let mut out = NbtCompound::new();
    out.insert("style", Nbt::String(icon.style.clone()));
    if let Some(color) = icon.color {
        out.insert("color", Nbt::Int(color.cast_signed()));
    }
    root.insert(ICON, Nbt::Compound(out));
}
