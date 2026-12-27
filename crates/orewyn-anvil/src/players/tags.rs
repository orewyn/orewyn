//! Vanilla's `Tags` of a player.

use crate::wire::{Nbt, NbtCompound};

const KEY: &str = "Tags";

pub(super) fn read_tags(root: &NbtCompound) -> Vec<String> {
    let Some(Nbt::List(list)) = root.get(KEY) else {
        return Vec::new();
    };
    let tags = list.items().iter().filter_map(Nbt::as_str);
    tags.map(str::to_owned).collect()
}

/// As vanilla, a player without tags has no `Tags`.
pub(super) fn write_tags(root: &mut NbtCompound, tags: &[String]) {
    if tags.is_empty() {
        root.remove(KEY);
    } else {
        let tags = tags.iter().cloned().map(Nbt::String).collect();
        root.insert(KEY, super::list(tags));
    }
}
