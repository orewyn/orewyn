//! Small NBT reads and writes that the block entity and item steps share.

use crate::model::appearance::DYES;
use crate::wire::{Nbt, NbtCompound, NbtList};

/// `name` with the `minecraft` namespace if it has none.
pub(crate) fn ensure_namespaced(name: &str) -> String {
    if name.contains(':') {
        name.to_owned()
    } else {
        format!("minecraft:{name}")
    }
}

/// The string at `key`.
pub(crate) fn str_at<'a>(c: &'a NbtCompound, key: &str) -> Option<&'a str> {
    c.get(key).and_then(Nbt::as_str)
}

/// Whether the `id` of `c` is `id`, with or without its namespace.
pub(crate) fn is_id(c: &NbtCompound, id: &str) -> bool {
    str_at(c, "id").is_some_and(|found| ensure_namespaced(found) == id)
}

/// Whether the `id` of `c` is one of `names`, which are separated by spaces and in the
/// `minecraft` namespace.
pub(crate) fn is_one_of(c: &NbtCompound, names: &str) -> bool {
    str_at(c, "id").is_some_and(|found| {
        let found = ensure_namespaced(found);
        let name = found.strip_prefix("minecraft:");
        name.is_some_and(|name| names.split_whitespace().any(|n| n == name))
    })
}

/// Whether `c` is the block entity of a sign.
pub(crate) fn is_sign(c: &NbtCompound) -> bool {
    matches!(
        str_at(c, "id"),
        Some("minecraft:sign" | "minecraft:hanging_sign")
    )
}

/// The number as an integer, whatever its tag.
#[expect(
    clippy::cast_possible_truncation,
    reason = "as Java's Number.longValue"
)]
pub(crate) fn number(tag: &Nbt) -> Option<i64> {
    match tag {
        Nbt::Byte(v) => Some(i64::from(*v)),
        Nbt::Short(v) => Some(i64::from(*v)),
        Nbt::Int(v) => Some(i64::from(*v)),
        Nbt::Long(v) => Some(*v),
        Nbt::Float(v) => Some(*v as i64),
        Nbt::Double(v) => Some(*v as i64),
        _ => None,
    }
}

/// The number at `key` as an `i32`, as Java's `Number.intValue`.
#[expect(clippy::cast_possible_truncation, reason = "as Java's Number.intValue")]
pub(crate) fn int_at(c: &NbtCompound, key: &str) -> Option<i32> {
    c.get(key).and_then(number).map(|v| v as i32)
}

/// Whether the number at `key` is not zero.
pub(crate) fn flag_at(c: &NbtCompound, key: &str) -> Option<bool> {
    c.get(key).and_then(number).map(|v| v != 0)
}

/// The items of the list at `key`.
pub(crate) fn list_at<'a>(c: &'a NbtCompound, key: &str) -> Option<&'a [Nbt]> {
    match c.get(key) {
        Some(Nbt::List(list)) => Some(list.items()),
        _ => None,
    }
}

/// The compound at `key`.
pub(crate) fn compound_at<'a>(c: &'a NbtCompound, key: &str) -> Option<&'a NbtCompound> {
    c.get(key).and_then(Nbt::as_compound)
}

/// A string tag.
pub(crate) fn text_tag(value: impl Into<String>) -> Nbt {
    Nbt::String(value.into())
}

/// A boolean, which NBT writes as a byte.
pub(crate) fn bool_tag(value: bool) -> Nbt {
    Nbt::Byte(i8::from(value))
}

/// A list tag. Items of different types are wrapped as vanilla writes them: `{"": x}`.
pub(crate) fn list(items: Vec<Nbt>) -> Nbt {
    let list = NbtList::new(items.clone()).unwrap_or_else(|_| {
        let wrapped = items.into_iter().map(|item| match item {
            Nbt::Compound(c) => Nbt::Compound(c),
            other => Nbt::Compound(NbtCompound::new().with("", other)),
        });
        // All compounds now, so the list cannot be mixed.
        NbtList::new(wrapped.collect()).unwrap_or_default()
    });
    Nbt::List(list)
}

/// A compound tag from its entries.
pub(crate) fn compound<'a>(entries: impl IntoIterator<Item = (&'a str, Nbt)>) -> Nbt {
    let mut c = NbtCompound::new();
    for (key, value) in entries {
        c.insert(key, value);
    }
    Nbt::Compound(c)
}

/// Moves the value at `from` to `to`, if there is one.
pub(crate) fn rename_key(c: &mut NbtCompound, from: &str, to: &str) {
    if let Some(value) = c.remove(from) {
        c.insert(to, value);
    }
}

/// Replaces the string tag with its new name in `table`, if it has one. A name
/// without a namespace is looked up in `minecraft`.
pub(crate) fn rename_tag(tag: &mut Nbt, table: &[(&str, &str)]) {
    let Nbt::String(old) = tag else { return };
    let name = ensure_namespaced(old);
    if let Some((_, new)) = table.iter().find(|(from, _)| *from == name) {
        (*new).clone_into(old);
    }
}

/// [`rename_tag`] on the string at `key`.
pub(crate) fn rename_at(c: &mut NbtCompound, key: &str, table: &[(&str, &str)]) {
    if let Some(tag) = c.get_mut(key) {
        rename_tag(tag, table);
    }
}

/// Changes each item of the list at `key`, of any type. A list that `f` leaves mixed
/// is wrapped as [`list`] does.
pub(crate) fn map_list(c: &mut NbtCompound, key: &str, f: impl FnMut(&mut Nbt)) {
    let Some(items) = list_at(c, key) else { return };
    let mut items = items.to_vec();
    items.iter_mut().for_each(f);
    c.insert(key, list(items));
}

/// The color name of a dye color number; vanilla takes unknown numbers as white.
pub(crate) fn dye_name(id: i32) -> &'static str {
    usize::try_from(id)
        .ok()
        .and_then(|i| DYES.get(i))
        .copied()
        .unwrap_or("white")
}
