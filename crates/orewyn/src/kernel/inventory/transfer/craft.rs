//! The crafter, as vanilla's `CrafterBlock` makes what its nine slots hold.

use orewyn_shared::world::behaviour::{BlockView, Pos, Side};

use super::Store;
use super::dispense::{data, level, received, side};
use super::holder::Holder;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::inventory::crafter;
use crate::model::item::{ItemStack, Made};

/// The level events: the sound of a craft, of a failed one, and the smoke.
const CRAFTED: i32 = 1049;
const FAILED: i32 = 1050;
const SMOKE: i32 = 2010;
/// How long a crafter shows that it crafts.
const CRAFTING_TICKS: u8 = 6;

/// Which way the crafter at `pos` gives out what it makes.
fn front<S: Store + ?Sized>(store: &mut S, pos: Pos) -> Option<Side> {
    let chunks = store.chunks()?;
    let registry = chunks.registry()?;
    let id = chunks.state(pos)?;
    if registry.block_name(id)? != "minecraft:crafter" {
        return None;
    }
    let orientation = registry
        .state(id)?
        .pairs()
        .find(|p| p.0 == "orientation")?
        .1;
    orientation.split_once('_').map(|(front, _)| side(front))
}

fn show<S: Store + ?Sized>(store: &mut S, pos: Pos, crafting: bool) {
    let value = if crafting { "true" } else { "false" };
    let next = store.chunks().and_then(|c| {
        let state = c.state(pos)?;
        let registry = c.registry()?;
        let properties: Vec<(&str, &str)> = registry
            .state(state)?
            .pairs()
            .map(|(k, v)| (k, if k == "crafting" { value } else { v }))
            .collect();
        registry.state_id(registry.block_name(state)?, &properties)
    });
    if let Some(next) = next {
        store.set_state(pos, next);
    }
}

/// Whether the block at `pos` shows a craft.
pub(super) fn crafting(chunks: &WorldChunks, pos: Pos) -> bool {
    let state = chunks.state(pos).and_then(|s| chunks.registry()?.state(s));
    state.is_some_and(|s| s.pairs().any(|p| p == ("crafting", "true")))
}

/// The tick of the crafter at `pos`.
pub(super) fn craft<S: Store>(store: &mut S, pos: Pos) {
    let Some(facing) = front(store, pos) else {
        return;
    };
    let Some(mut own) = Holder::at(store, pos) else {
        return;
    };
    let items = store.items();
    let Some(made) = crafter::result(&items, &own.slots) else {
        store.effect(pos, level(FAILED, 0));
        return;
    };
    show(store, pos, true);
    if let Some(chunks) = store.chunks() {
        chunks.live.crafting.insert(pos, CRAFTING_TICKS);
    }
    let left = leftovers(&own, &made, &items);
    for stack in std::iter::once(made.stack).chain(left) {
        store.made(&stack);
        give(store, pos, facing, stack);
    }
    for slot in 0..own.slots.len() {
        own.take_one(slot);
    }
    own.save(store);
}

/// What stays of the ingredients, such as the buckets of milk.
fn leftovers(own: &Holder, made: &Made, items: &crate::model::item::ItemData) -> Vec<ItemStack> {
    let slots = own.slots.iter().enumerate();
    slots
        .filter_map(|(slot, stack)| {
            let stack = stack.as_ref()?;
            if made.keep.contains(&slot) {
                return stack.with_count(1);
            }
            let kind = items.table.get(stack.kind.remainder.as_deref()?)?;
            ItemStack::new(kind, 1)
        })
        .collect()
}

/// Moves a stack into the container in front, one item at a time, and throws what is left.
fn give<S: Store>(store: &mut S, pos: Pos, facing: Side, stack: ItemStack) {
    let to = facing.from(pos);
    let mut left = Some(stack);
    if let Some(mut into) = Holder::at(store, to) {
        let was_empty = into.is_empty();
        while let Some(stack) = left.take() {
            let rest = stack.with_count(stack.count - 1);
            let refused = stack
                .with_count(1)
                .and_then(|one| into.add(one, facing.opposite()));
            if refused.is_some() {
                left = Some(stack);
                break;
            }
            left = rest;
        }
        received(store, &mut into, to, was_empty);
    }
    if let Some(stack) = left {
        store.throw(pos, facing, stack);
        store.effect(pos, level(CRAFTED, 0));
        store.effect(pos, level(SMOKE, data(facing)));
    }
}

/// Counts down the crafters that show their craft.
pub(super) fn cool_down<S: Store>(store: &mut S) {
    let Some(chunks) = store.chunks() else {
        return;
    };
    let mut done = Vec::new();
    chunks.live.crafting.retain(|pos, ticks| {
        *ticks = ticks.saturating_sub(1);
        if *ticks == 0 {
            done.push(*pos);
        }
        *ticks > 0
    });
    for pos in done {
        show(store, pos, false);
    }
}
