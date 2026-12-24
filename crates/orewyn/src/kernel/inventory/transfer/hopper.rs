//! Hoppers, as vanilla's `HopperBlockEntity` ticks them.
//!
//! `ponytail:` every hopper near a player reads its container each tick that it is not cooling
//! down, and the cooldown is not saved. Upgrade path: sleep until something near it changes
//! (the design rule of milestone 0.4.1).

use std::collections::BTreeMap;

use orewyn_shared::world::behaviour::{BlockView, Pos, Side};

use super::holder::Holder;
use super::{Area, Store, composter};
use crate::kernel::inventory::container::Kind;

/// Ticks between two moves of a hopper.
const COOLDOWN: i32 = 8;

#[derive(Debug, Clone, Copy, Default)]
struct Hopper {
    cooldown: i32,
    /// The game time of its last tick.
    ticked: i64,
    /// When it was added, which is the order that hoppers tick in.
    added: u64,
}

/// The hoppers of one world.
#[derive(Debug, Default)]
pub(crate) struct Hoppers {
    all: BTreeMap<Pos, Hopper>,
    added: u64,
}

impl Hoppers {
    /// Takes up the hopper at `pos`; a known one stays as it is.
    pub(crate) fn add(&mut self, pos: Pos) {
        let added = &mut self.added;
        self.all.entry(pos).or_insert_with(|| {
            *added += 1;
            Hopper {
                added: *added,
                ..Hopper::default()
            }
        });
    }

    pub(crate) fn remove(&mut self, pos: Pos) {
        self.all.remove(&pos);
    }

    /// Where the hoppers are, in the order that they tick.
    pub(crate) fn in_order(&self) -> Vec<Pos> {
        let mut all: Vec<_> = self.all.iter().map(|(&pos, h)| (h.added, pos)).collect();
        all.sort_unstable();
        all.into_iter().map(|h| h.1).collect()
    }

    /// A hopper that was empty got items from the one that ticked at `from`: it waits, one
    /// tick less if it has had its turn in this tick.
    fn received(&mut self, pos: Pos, from: Option<i64>) {
        if let Some(h) = self.all.get_mut(&pos)
            && h.cooldown <= COOLDOWN
        {
            h.cooldown = COOLDOWN - i32::from(from.is_some_and(|from| h.ticked >= from));
        }
    }
}

/// Which way the hopper at `pos` points, and whether no signal holds it.
fn state<S: Store + ?Sized>(store: &mut S, pos: Pos) -> Option<(Side, bool)> {
    let chunks = store.chunks()?;
    let state = chunks.registry()?.state(chunks.state(pos)?)?;
    let get = |name: &str| state.pairs().find(|p| p.0 == name).map(|p| p.1);
    let facing = match get("facing")? {
        "north" => Side::North,
        "south" => Side::South,
        "west" => Side::West,
        "east" => Side::East,
        _ => Side::Down,
    };
    Some((facing, get("enabled") == Some("true")))
}

/// One tick of the hopper at `pos`.
pub(super) fn tick<S: Store>(store: &mut S, pos: Pos) {
    let Some(chunks) = store.chunks() else {
        return;
    };
    let now = chunks.now();
    let Some(hopper) = chunks.live.hoppers.all.get_mut(&pos) else {
        return;
    };
    hopper.cooldown -= 1;
    hopper.ticked = now;
    if hopper.cooldown > 0 {
        return;
    }
    hopper.cooldown = 0;
    let Some((facing, true)) = state(store, pos) else {
        return;
    };
    let mut moved = eject(store, pos, facing);
    moved |= suck(store, pos);
    if moved
        && let Some(chunks) = store.chunks()
        && let Some(hopper) = chunks.live.hoppers.all.get_mut(&pos)
    {
        hopper.cooldown = COOLDOWN;
    }
}

/// A hopper at `pos` that was empty got items. `from_hopper` says that a hopper gave them.
pub(super) fn received<S: Store + ?Sized>(store: &mut S, pos: Pos, from_hopper: bool) {
    if let Some(chunks) = store.chunks() {
        let from = from_hopper.then(|| chunks.now());
        chunks.live.hoppers.received(pos, from);
    }
}

/// Moves one item into the container that the hopper points into.
fn eject<S: Store>(store: &mut S, pos: Pos, facing: Side) -> bool {
    let Some(mut own) = Holder::at(store, pos).filter(|h| !h.is_empty()) else {
        return false;
    };
    let to = facing.from(pos);
    let face = facing.opposite();
    if (0..own.slots.len()).any(|slot| composter::feed(store, &mut own, slot, to) == Some(true)) {
        own.save(store);
        return true;
    }
    let Some(mut into) = Holder::at(store, to).filter(|h| !h.is_full(face)) else {
        return false;
    };
    let was_empty = into.is_empty();
    for slot in 0..own.slots.len() {
        let before = own.slots[slot].clone();
        let Some(one) = own.take_one(slot) else {
            continue;
        };
        if into.add(one, face).is_some() {
            own.slots[slot] = before;
            continue;
        }
        own.save(store);
        if was_empty && into.kind == Kind::Hopper {
            received(store, to, true);
        }
        into.save(store);
        return true;
    }
    false
}

/// Takes one item from the container above, or else the item stacks that lie there.
fn suck<S: Store>(store: &mut S, pos: Pos) -> bool {
    let own = Holder::at(store, pos).filter(|h| !h.is_full(Side::Down));
    // Vanilla's suck area: from the rim of the bowl to the top of the block above.
    let [x, y, z] = pos.map(f64::from);
    let area = [[x, y + 11.0 / 16.0, z], [x + 1.0, y + 2.0, z + 1.0]];
    own.is_some_and(|own| fill_from(store, own, Some(pos), Side::Up.from(pos), area))
}

/// Fills `own` from the container at `above`, or else from the item stacks in `area`. `block`
/// is where `own` is if it is a hopper block, which then waits.
pub(super) fn fill_from<S: Store>(
    store: &mut S,
    mut own: Holder,
    block: Option<Pos>,
    above: Pos,
    area: Area,
) -> bool {
    let was_empty = own.is_empty();
    if let Some(taken) = composter::extract(store, &mut own, above) {
        if taken {
            own.save(store);
        }
        return taken;
    }
    let Some(mut from) = Holder::at_except(store, above, own.cart()) else {
        // Only a hopper block is stopped; a minecart picks up all the same.
        if block.is_some() && covered(store, above) {
            return false;
        }
        return gather(store, &mut own, block, area);
    };
    let hopper = from.kind == Kind::Hopper && from.cart().is_none();
    for slot in from.reached(Side::Down) {
        if !from.gives(slot, Side::Down) {
            continue;
        }
        let before = from.slots[slot].clone();
        let Some(one) = from.take_one(slot) else {
            continue;
        };
        if own.add(one, Side::Up).is_some() {
            from.slots[slot] = before;
            continue;
        }
        from.save(store);
        if was_empty && let Some(pos) = block {
            // ponytail: a hopper above that has not ticked yet counts as earlier. Upgrade
            // path: compare with the last tick of the giver, as vanilla does.
            received(store, pos, hopper);
        }
        own.save(store);
        return true;
    }
    false
}

/// Whether the block at `above` is a full cube, which keeps items from a hopper under it.
/// Beehives do not (`#does_not_block_hoppers`).
fn covered<S: Store + ?Sized>(store: &mut S, above: Pos) -> bool {
    let Some(chunks) = store.chunks() else {
        return false;
    };
    let Some(state) = chunks.state(above) else {
        return false;
    };
    let name = chunks.registry().and_then(|r| r.block_name(state));
    !matches!(name, Some("minecraft:beehive" | "minecraft:bee_nest"))
        && chunks.traits(state).is_some_and(|t| t.full_cube)
}

/// Takes the first item stack in `area` that fits, or what fits of each.
pub(super) fn gather<S: Store>(
    store: &mut S,
    own: &mut Holder,
    block: Option<Pos>,
    area: Area,
) -> bool {
    let was_empty = own.is_empty();
    store.pick_up(area, &mut |store, stack| {
        let count = stack.count;
        let left = own.add(stack, Side::Up);
        if left.as_ref().map_or(0, |s| s.count) < count {
            if was_empty && let Some(pos) = block {
                received(store, pos, false);
            }
            own.save(store);
        }
        left
    })
}
