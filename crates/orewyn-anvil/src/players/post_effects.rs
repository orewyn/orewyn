//! Vanilla's `post_effects` of a player.

use crate::wire::{Nbt, NbtCompound};

const KEY: &str = "post_effects";

pub(super) fn read(root: &NbtCompound) -> Vec<String> {
    let Some(Nbt::List(list)) = root.get(KEY) else {
        return Vec::new();
    };
    let effects = list.items().iter().filter_map(Nbt::as_str);
    effects.map(str::to_owned).collect()
}

/// As vanilla, also a player without any has the list.
pub(super) fn write(root: &mut NbtCompound, effects: &[String]) {
    let effects = effects.iter().cloned().map(Nbt::String).collect();
    root.insert(KEY, super::list(effects));
}
