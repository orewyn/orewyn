//! A stack as the fact that an item predicate reads.

use std::collections::BTreeMap;

use super::id;
use crate::model::DeedItem;
use crate::model::item::{ItemData, ItemKind, Nbt, NbtCompound};
use crate::vanilla::progress::{Fact, TriggerEvent};

pub(super) fn held(items: &ItemData, stack: Option<&DeedItem>) -> Fact {
    stack.map_or(Fact::Absent, |stack| item(items, stack))
}

/// The item, its count and its components: those of the stack over the defaults that
/// the item table knows.
///
/// ponytail: a default `item_name` or an empty default list is not here, so a predicate
/// on one is false; upgrade path: the default components of the item reports, as the
/// `clear` command reads them.
pub(super) fn item(items: &ItemData, stack: &DeedItem) -> Fact {
    let mut components = BTreeMap::new();
    if let Some(kind) = items.table.get(&stack.name) {
        defaults(kind, &mut components);
    }
    let mut input = &*stack.components;
    let changes = if input.is_empty() {
        NbtCompound::new()
    } else {
        NbtCompound::decode_stored(&mut input).unwrap_or_default()
    };
    for (name, value) in changes.iter() {
        match name.strip_prefix('!') {
            Some(removed) => components.remove(removed),
            None => components.insert(name.to_owned(), Fact::Nbt(value.clone())),
        };
    }
    if stack.damage > 0 {
        let damage = i32::try_from(stack.damage).unwrap_or(i32::MAX);
        let damage = Fact::Nbt(Nbt::Int(damage));
        components.insert("minecraft:damage".to_owned(), damage);
    }
    Fact::record([
        ("id", id(&stack.name)),
        ("count", Fact::Number(stack.count.into())),
        ("components", Fact::record(components)),
    ])
}

fn defaults(kind: &ItemKind, out: &mut BTreeMap<String, Fact>) {
    if kind.max_damage > 0 {
        out.insert("minecraft:damage".to_owned(), Fact::Nbt(Nbt::Int(0)));
    }
    // No predicate that is read asks which song it is.
    if kind.song.is_some() {
        out.insert("minecraft:jukebox_playable".to_owned(), Fact::Bool(true));
    }
}

/// `event` with the stack that changed, the whole inventory and how full it is.
pub(super) fn inventory(
    data: &ItemData,
    event: TriggerEvent,
    changed: &DeedItem,
    items: &[DeedItem],
    [occupied, full, empty]: [u32; 3],
) -> TriggerEvent {
    let count = |n: u32| Fact::Number(n.into());
    let slots = Fact::record([
        ("occupied", count(occupied)),
        ("full", count(full)),
        ("empty", count(empty)),
    ]);
    event
        .with("changed", item(data, changed))
        .with(
            "items",
            Fact::List(items.iter().map(|i| item(data, i)).collect()),
        )
        .with("slots", slots)
}
