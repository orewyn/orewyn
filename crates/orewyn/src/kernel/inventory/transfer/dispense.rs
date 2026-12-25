//! Droppers and dispensers, as vanilla's `DropperBlock` and `DispenserBlock` give out an item
//! ([redstone](../../../../../../docs/design/redstone.md#droppers-and-dispensers)).

use orewyn_shared::world::behaviour::{BlockView, Effect, Held, ItemEdit, Pos, Side};
use orewyn_shared::world::ticks::TickRandom;

use self::behaviour::Behaviour;
use super::holder::Holder;
use super::{Store, composter, craft, hopper};
use crate::kernel::inventory::container::Kind;
use crate::model::item::ItemStack;

/// Keeps the random source of the slot apart from those of ticks and drops.
const SALT: u64 = 0xD15E;
/// The level events: a click, the click of an empty one, and the smoke.
const DISPENSED: i32 = 1000;
const FAILED: i32 = 1001;
const SMOKE: i32 = 2000;

mod act;
mod equip;

pub(super) use equip::dress_stand;
mod behaviour;

/// Which way the block at `pos` faces, and whether it is a dispenser and no dropper.
fn facing<S: Store + ?Sized>(store: &mut S, pos: Pos) -> Option<(Side, bool)> {
    let chunks = store.chunks()?;
    let registry = chunks.registry()?;
    let id = chunks.state(pos)?;
    let dispenser = match registry.block_name(id)? {
        "minecraft:dispenser" => true,
        "minecraft:dropper" => false,
        _ => return None,
    };
    let facing = side(registry.state(id)?.pairs().find(|p| p.0 == "facing")?.1);
    Some((facing, dispenser))
}

/// One of the slots that hold something, each as likely as the others.
fn pick<S: Store + ?Sized>(store: &mut S, pos: Pos, slots: &[Option<ItemStack>]) -> Option<usize> {
    let now = store.chunks().map_or(0, |c| c.now());
    let [x, y, z] = pos.map(|v| i64::from(v).cast_unsigned());
    let mut random = TickRandom::new(&[SALT, x, y, z, now.cast_unsigned()]);
    let full = slots.iter().enumerate().filter(|(_, s)| s.is_some());
    let mut picked = None;
    for (seen, (slot, _)) in (1_u64..).zip(full) {
        if random.next_u64().is_multiple_of(seen) {
            picked = Some(slot);
        }
    }
    picked
}

/// The tick of the dropper or dispenser at `pos`.
pub(super) fn dispense<S: Store>(store: &mut S, pos: Pos) {
    let Some((facing, dispenser)) = facing(store, pos) else {
        craft::craft(store, pos);
        return;
    };
    let Some(mut own) = Holder::at(store, pos) else {
        return;
    };
    let Some(slot) = pick(store, pos, &own.slots) else {
        store.effect(pos, level(FAILED, 0));
        return;
    };
    if !dispenser && insert(store, &mut own, slot, pos, facing) {
        return;
    }
    let behaviour = own.slots[slot]
        .as_ref()
        .and_then(|s| behaviour::of(s.kind.name.as_str()))
        .filter(|_| dispenser);
    let done = behaviour.and_then(|b| used(store, pos, facing, &mut own, slot, b));
    let succeeded = match (done, behaviour) {
        (Some(()), _) => true,
        (None, Some(b)) if !b.throws() || act::stops(store, facing.from(pos), b) => false,
        (None, _) => {
            if let Some(one) = own.take_one(slot) {
                store.throw(pos, facing, one);
            }
            true
        }
    };
    own.save(store);
    // A shot is heard by its own sound, without the click.
    if !(succeeded && behaviour.is_some_and(Behaviour::shoots)) {
        store.effect(pos, level(if succeeded { DISPENSED } else { FAILED }, 0));
    }
    store.effect(pos, level(SMOKE, data(facing)));
}

/// Vanilla numbers the directions so: down, up, north, south, west, east.
pub(super) const fn data(facing: Side) -> i32 {
    match facing {
        Side::Down => 0,
        Side::Up => 1,
        Side::North => 2,
        Side::South => 3,
        Side::West => 4,
        Side::East => 5,
    }
}

pub(super) fn side(name: &str) -> Side {
    match name {
        "down" => Side::Down,
        "up" => Side::Up,
        "north" => Side::North,
        "south" => Side::South,
        "west" => Side::West,
        _ => Side::East,
    }
}

pub(super) const fn level(event: i32, data: i32) -> Effect {
    Effect::Level { event, data }
}

/// A dropper moves one item into the container that it faces. Returns whether there is one.
fn insert<S: Store>(store: &mut S, own: &mut Holder, slot: usize, pos: Pos, facing: Side) -> bool {
    let to = facing.from(pos);
    if let Some(fed) = composter::feed(store, own, slot, to) {
        if fed {
            own.save(store);
        }
        return true;
    }
    let Some(mut into) = Holder::at(store, to) else {
        return false;
    };
    let was_empty = into.is_empty();
    let before = own.slots[slot].clone();
    let Some(one) = own.take_one(slot) else {
        return true;
    };
    if into.add(one, facing.opposite()).is_some() {
        own.slots[slot] = before;
        return true;
    }
    own.save(store);
    received(store, &mut into, to, was_empty);
    true
}

/// Keeps what moved into the container at `to`.
pub(super) fn received<S: Store>(store: &mut S, into: &mut Holder, to: Pos, was_empty: bool) {
    if was_empty && into.kind == Kind::Hopper {
        hopper::received(store, to, false);
    }
    into.save(store);
}

/// Uses the item in `slot` on what is in front. `None` where it cannot.
fn used<S: Store>(
    store: &mut S,
    pos: Pos,
    facing: Side,
    own: &mut Holder,
    slot: usize,
    behaviour: Behaviour,
) -> Option<()> {
    let stack = own.slots[slot].clone()?;
    let held = act::act(store, pos, facing, behaviour, &stack)?;
    spend(store, pos, facing, own, slot, held);
    Some(())
}

/// What the use costs the dispenser.
fn spend<S: Store>(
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

#[cfg(test)]
mod tests;
