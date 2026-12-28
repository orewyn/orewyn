//! What clients see of mobs and of what they drop.

use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::protocol::generated::types::{EntityDataValue, ItemStack};

use super::worlds::entity_kind;

/// The metadata index of a dropped item's stack.
const STACK: u8 = 8;

/// The stack that each new item entity showed first. A later count of 2 is two that merged.
pub fn dropped(of: &[Other]) -> Vec<i32> {
    dropped_stacks(of)
        .into_iter()
        .map(|(item, _)| item)
        .collect()
}

/// [`dropped`] with how many items each stack held.
pub fn dropped_stacks(of: &[Other]) -> Vec<(i32, i32)> {
    let stack = |wanted: i32| {
        of.iter().find_map(|o| match o {
            Other::Described { id, values } if *id == wanted => {
                values.iter().find_map(|v| match v {
                    (
                        STACK,
                        EntityDataValue::ItemStack {
                            value: ItemStack::Stack { item, count, .. },
                        },
                    ) => Some((item.0, count.0)),
                    _ => None,
                })
            }
            _ => None,
        })
    };
    let kind_of_items = entity_kind("item");
    of.iter()
        .filter_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == kind_of_items => stack(*id),
            _ => None,
        })
        .collect()
}

/// The byte that `of` says the entity has now at `index`.
pub fn byte(of: &[Other], entity: i32, index: u8) -> Option<i8> {
    of.iter().rev().find_map(|o| match o {
        Other::Described { id, values } if *id == entity => values.iter().find_map(|v| match v {
            (i, EntityDataValue::Byte { value }) if *i == index => Some(*value),
            _ => None,
        }),
        _ => None,
    })
}

pub fn spawned(of: &[Other], kind: &str) -> usize {
    let wanted = entity_kind(kind);
    of.iter()
        .filter(|o| matches!(o, Other::Spawned { kind, .. } if *kind == wanted))
        .count()
}

/// Whether `of` saw the entity go.
pub fn removed(of: &[Other], entity: i32) -> bool {
    of.iter()
        .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&entity)))
}
