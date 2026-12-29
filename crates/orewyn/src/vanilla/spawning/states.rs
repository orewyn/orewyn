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

/// What the block tags say about one block.
#[derive(Clone, Copy, Default)]
struct Named {
    suffocates: bool,
    no_room: bool,
    /// The types that burn in it.
    burning: u128,
    /// The types that it does not endanger.
    immune: u128,
}

impl Named {
    fn of(name: &str, tags: &BlockTags, kinds: &[Kind], burnable: u128) -> Self {
        let is_in = |tag: &str| tags.get(tag).is_some_and(|t| t.contains(name));
        Self {
            suffocates: is_in("causes_suffocation"),
            no_room: is_in("prevent_mob_spawning_inside"),
            burning: if is_in("fire") { burnable } else { 0 },
            immune: bits(kinds, |k| is_in(&k.immune)),
        }
    }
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
    let all = bits(kinds, |_| true);
    // The tags name blocks, so each block is looked up once for all of its states.
    let named = blocks
        .block_names()
        .iter()
        .map(|name| Named::of(name, tags, kinds, burnable))
        .collect::<Vec<_>>();
    states
        .iter()
        .zip(0..)
        .map(|(&kind, state): (&u16, u32)| {
            let &(on, hurts, flags) = raw.get(usize::from(kind))?;
            let block = blocks.state(state).map(|s| s.block as usize);
            let of = block
                .and_then(|b| named.get(b))
                .copied()
                .unwrap_or_default();
            let conducts = flags & SUFFOCATES != 0 && of.suffocates;
            let inside = if flags & ROOM != 0 && !of.no_room {
                all & !((hurts | of.burning) & !of.immune)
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
