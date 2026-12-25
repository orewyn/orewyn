//! How many of each item some stacks hold, with what is inside them.

use std::collections::BTreeMap;
use std::sync::Arc;

use super::Item;
use crate::model::hash_bytes;
use crate::model::item::{ContainerFormat, ItemData, ItemStack};

/// How many of each item.
pub(super) type Held = BTreeMap<Item, u32>;

/// How deep items inside items are counted: a bundle in a bundle in a shulker box.
const DEPTH: u8 = 4;

pub(super) fn count<'a>(items: &ItemData, stacks: impl IntoIterator<Item = &'a ItemStack>) -> Held {
    let mut held = Held::new();
    for stack in stacks {
        tally(items, &mut held, stack, 1, DEPTH);
    }
    held
}

/// Adds `times` of `stack`, and of each item inside it. What is inside is no part of what
/// tells the holder apart, so that filling a bundle is no new bundle.
fn tally(items: &ItemData, held: &mut Held, stack: &ItemStack, times: u32, depth: u8) {
    let count = times * u32::from(stack.count);
    let format: Option<&dyn ContainerFormat> = items.format.as_deref();
    let inside = format
        .filter(|_| depth > 0)
        .and_then(|f| f.contents(&items.table, &stack.components));
    let own = inside.as_ref().map_or(&*stack.components, |(own, _)| own);
    let parts = if own.is_empty() { 0 } else { hash_bytes(own) };
    let item = (Arc::from(stack.kind.name.as_str()), parts);
    *held.entry(item).or_default() += count;
    for inner in inside.iter().flat_map(|(_, stacks)| stacks) {
        tally(items, held, inner, count, depth - 1);
    }
}
