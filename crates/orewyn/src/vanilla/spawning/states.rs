//! What each block state is to the cycle: the facts of `reports/spawn.json`, with the block
//! tags of the world's packs on top.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::BlockRegistry;
use serde::Deserialize;

use super::types::Kind;

/// What a block state is to the cycle.
#[derive(Debug, Clone, Copy)]
pub(super) struct Block {
    /// The types that may stand on it.
    pub on: u128,
    /// The types that may stand in it.
    pub inside: u128,
    pub flags: u8,
}

pub(super) const CONDUCTOR: u8 = 1;
pub(super) const WATER: u8 = 2;
pub(super) const LAVA: u8 = 4;
pub(super) const AIR: u8 = 8;
/// Of the report only: a mob has room in it, whatever its type and tags.
const ROOM: u8 = 16;
/// Of the report only: a conductor if it is in `#causes_suffocation`.
const SUFFOCATES: u8 = 32;

/// A block state in no block tag.
#[derive(Deserialize)]
pub(super) struct RawBlock {
    on: String,
    /// The types that it endangers.
    hurts: String,
    flags: u8,
}

/// The members of each block tag, by block name.
type BlockTags = BTreeMap<String, BTreeSet<String>>;

/// The bits of the types that `test` takes.
fn bits(kinds: &[Kind], test: impl Fn(&Kind) -> bool) -> u128 {
    let taken = kinds.iter().filter(|k| test(k));
    taken.fold(0, |set, k| set | k.bit)
}

/// One [`Block`] for each state of `states`, which names its entry of `raw`; `None` when
/// the report names a kind that it does not list or a set that is no number.
pub(super) fn tagged(
    raw: &[RawBlock],
    states: &[u16],
    kinds: &[Kind],
    blocks: &BlockRegistry,
    tags: &BlockTags,
) -> Option<Vec<Block>> {
    let set = |hex: &str| u128::from_str_radix(hex, 16).ok();
    let raw = raw
        .iter()
        .map(|b| Some((set(&b.on)?, set(&b.hurts)?, b.flags)))
        .collect::<Option<Vec<_>>>()?;
    let burnable = bits(kinds, |k| !k.fire_immune);
    states
        .iter()
        .zip(0..)
        .map(|(&kind, state): (&u16, u32)| {
            let &(on, hurts, flags) = raw.get(usize::from(kind))?;
            let name = blocks.block_name(state).unwrap_or_default();
            let is_in = |tag: &str| tags.get(tag).is_some_and(|t| t.contains(name));
            let conducts = flags & SUFFOCATES != 0 && is_in("causes_suffocation");
            let room = flags & ROOM != 0 && !is_in("prevent_mob_spawning_inside");
            let inside = if room {
                let burning = if is_in("fire") { burnable } else { 0 };
                let immune = bits(kinds, |k| is_in(&k.immune));
                bits(kinds, |_| true) & !((hurts | burning) & !immune)
            } else {
                0
            };
            Some(Block {
                on,
                inside,
                flags: flags & (CONDUCTOR | WATER | LAVA | AIR) | u8::from(conducts),
            })
        })
        .collect()
}
