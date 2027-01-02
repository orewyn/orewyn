//! Items that hoppers and droppers put into composters, and the bone meal that a hopper takes out,
//! as in vanilla.

use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::behaviour::{BlockView, Effect, Pos, Side};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use super::Store;
use super::holder::Holder;
use crate::kernel::chunks::WorldChunks;
use crate::model::item::ItemStack;

/// Keeps the random source of the layers apart from those of ticks and drops.
const SALT: u64 = 0xC0_4905;
/// The level of a composter that is full.
const FULL: u8 = 7;
/// The level event of an item that goes in; its data says whether the level rose.
const FILLED: i32 = 1500;

/// The level of a composter of this state; `None` for another block.
pub(crate) fn level_of(registry: &BlockRegistry, id: u32) -> Option<u8> {
    if registry.block_name(id)? != "minecraft:composter" {
        return None;
    }
    let level = registry.state(id)?.pairs().find(|p| p.0 == "level")?.1;
    level.parse().ok()
}

/// The level of the composter at `pos`; `None` for another block.
pub(crate) fn level_at(chunks: &WorldChunks, pos: Pos) -> Option<u8> {
    level_of(chunks.registry()?, chunks.state(pos)?)
}

fn level<S: Store + ?Sized>(store: &mut S, pos: Pos) -> Option<u8> {
    level_at(store.chunks()?, pos)
}

/// One item of `stack` that a hopper or a dropper puts into the composter at `pos`, if it
/// composts and the composter is not full. The first layer always stays.
///
/// `ponytail:` vanilla's rule, for the movers of the core only. It leaves with them.
pub(crate) fn fill(chunks: &WorldChunks, pos: Pos, stack: &ItemStack) -> Option<Reaction> {
    let now = level_at(chunks, pos).filter(|&level| level < FULL)?;
    let chance = u64::from(stack.kind.compost);
    if chance == 0 {
        return None;
    }
    let [x, y, z] = pos.map(|v| i64::from(v).cast_unsigned());
    let time = chunks.now().cast_unsigned();
    let mut random = TickRandom::new(&[chunks.seed().cast_unsigned(), SALT, x, y, z, time]);
    let rises = now == 0 || random.next_u64() % 100 < chance;
    let next = (now + 1).to_string();
    let blocks = (rises.then(|| chunks.registry()).flatten())
        .and_then(|r| r.state_id_or_default("minecraft:composter", &[("level", &next)]))
        .map(|state| (pos, state));
    let event = Effect::Level {
        event: FILLED,
        data: i32::from(rises),
    };
    Some(Reaction {
        blocks: blocks.into_iter().collect(),
        effects: vec![(pos, event)],
        ..Reaction::default()
    })
}

/// Puts one item of `slot` into the composter at `to`, and returns whether it went in. `None`
/// where there is no composter.
pub(super) fn feed<S: Store>(
    store: &mut S,
    own: &mut Holder,
    slot: usize,
    to: Pos,
) -> Option<bool> {
    level(store, to)?;
    let Some(stack) = own.slots[slot].as_ref() else {
        return Some(false);
    };
    // ponytail: a claimant that takes nothing is asked again each tick for each slot, as
    // vanilla tries each tick. Upgrade path: wait until the composter or the slot changes.
    if let Some(taken) = store.claimed_compost(to, &stack.kind.name) {
        if taken {
            own.take_one(slot);
        }
        return Some(taken);
    }
    let reaction = store.chunks().and_then(|chunks| fill(chunks, to, stack));
    let Some(reaction) = reaction else {
        return Some(false);
    };
    own.take_one(slot);
    store.react(reaction);
    Some(true)
}

/// Takes the bone meal of a ready composter at `above` into `own`, and returns whether it did.
/// `None` where there is no composter.
pub(super) fn extract<S: Store>(store: &mut S, own: &mut Holder, above: Pos) -> Option<bool> {
    if level(store, above)? != 8 {
        return Some(false);
    }
    let items = store.items();
    let kind = items.table.get("minecraft:bone_meal");
    let Some(bone_meal) = kind.and_then(|kind| ItemStack::new(kind, 1)) else {
        return Some(false);
    };
    let made = bone_meal.clone();
    if own.add(bone_meal, Side::Up).is_some() {
        return Some(false);
    }
    store.made(&made);
    let chunks = store.chunks()?;
    let state = chunks
        .registry()?
        .state_id_or_default("minecraft:composter", &[("level", "0")])?;
    store.react(Reaction {
        blocks: vec![(above, state)],
        ..Reaction::default()
    });
    Some(true)
}
