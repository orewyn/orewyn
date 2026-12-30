//! Items that hoppers and droppers put into composters, and the bone meal that a hopper takes out,
//! as in vanilla.

use orewyn_shared::world::BlockRegistry;
use orewyn_shared::world::behaviour::{BlockUse, BlockView, Held, ItemFacts, Pos, Side, Used};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use super::Store;
use super::holder::Holder;
use crate::kernel::chunks::WorldChunks;
use crate::model::item::ItemStack;

/// Keeps the random source of the layers apart from those of ticks and drops.
const SALT: u64 = 0xC0_4905;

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

/// What the providers make of a click on the composter at `pos` with the item of `stack`.
pub(crate) fn click(chunks: &mut WorldChunks, pos: Pos, stack: &ItemStack) -> Option<Reaction> {
    let [x, y, z] = pos.map(|v| i64::from(v).cast_unsigned());
    let now = chunks.now().cast_unsigned();
    let mut random = TickRandom::new(&[chunks.seed().cast_unsigned(), SALT, x, y, z, now]);
    let used = BlockUse {
        pos,
        face: Side::Up,
        cursor: [0.5, 1.0, 0.5],
        item: Some(&stack.kind.name),
        eyes: [0.0; 3],
        yaw: 0.0,
        pitch: 0.0,
        facts: ItemFacts {
            compost: stack.kind.compost,
            ..ItemFacts::default()
        },
        hungry: false,
    };
    let provider = chunks.behaviour(chunks.state(pos)?)?;
    match provider.use_block(chunks, &used, &mut random) {
        Used::Done {
            reaction,
            held: Held::UseOne,
        } => Some(reaction),
        _ => None,
    }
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
    let reaction = store.chunks().and_then(|chunks| click(chunks, to, stack));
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
