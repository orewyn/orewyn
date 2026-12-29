//! What a use costs a dispenser, and where what it gets back goes.

use orewyn_shared::world::behaviour::{Held, ItemEdit, Pos, Side};

use super::super::Store;
use super::super::holder::Holder;
use crate::model::item::ItemStack;

/// What the use costs the dispenser.
pub(super) fn spend<S: Store>(
    store: &mut S,
    pos: Pos,
    facing: Side,
    own: &mut Holder,
    slot: usize,
    held: Held,
) {
    match held {
        Held::Keep => {}
        Held::UseOne => {
            own.take_one(slot);
        }
        Held::Becomes(name) => {
            let items = store.items();
            let new = items.table.get(&name).and_then(|k| ItemStack::new(k, 1));
            if let Some(new) = &new {
                store.made(new);
            }
            replace(store, pos, facing, own, slot, new);
        }
        Held::Edited(edit) => {
            if edit == ItemEdit::WaterBottle {
                let new = water_bottle(store);
                if let Some(new) = &new {
                    store.made(new);
                }
                replace(store, pos, facing, own, slot, new);
            }
        }
        Held::Damage(cost) => {
            if let Some(stack) = &mut own.slots[slot] {
                stack.damage = stack.damage.saturating_add(cost);
                if stack.kind.max_damage > 0 && stack.damage >= stack.kind.max_damage {
                    own.slots[slot] = None;
                }
            }
        }
    }
}

fn water_bottle<S: Store>(store: &mut S) -> Option<ItemStack> {
    let items = store.items();
    let potion = items.table.get("minecraft:potion")?;
    let mut bottle = ItemStack::new(potion, 1)?;
    let edited = items.format.as_ref()?.edited(&[], &ItemEdit::WaterBottle);
    bottle.components = edited.into();
    Some(bottle)
}

/// Uses one item up and keeps what it turned into: in its slot if that is free now, else
/// wherever there is room, else thrown out.
fn replace<S: Store>(
    store: &mut S,
    pos: Pos,
    facing: Side,
    own: &mut Holder,
    slot: usize,
    new: Option<ItemStack>,
) {
    own.take_one(slot);
    let Some(new) = new else {
        return;
    };
    if own.slots[slot].is_none() {
        own.slots[slot] = Some(new);
    } else if let Some(left) = own.add(new, Side::Up) {
        store.throw(pos, facing, left);
    }
}
