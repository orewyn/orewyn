//! What each block state is to the cycle: the facts of `reports/spawn.json`, with the block
//! tags of the world's packs on top.

use std::collections::BTreeMap;

use orewyn_datapack::{RegistryTags, Tag};
use orewyn_shared::world::BlockRegistry;
use serde::{Deserialize, Serialize};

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
#[derive(Debug, PartialEq, Deserialize, Serialize)]
pub(super) struct RawBlock {
    on: String,
    /// The types that it endangers.
    hurts: String,
    flags: u8,
}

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

/// What [`Named`] asks of the tags, each looked up once, not once for each block.
struct Asked<'a> {
    suffocates: Option<&'a Tag>,
    no_room: Option<&'a Tag>,
    fire: Option<&'a Tag>,
    /// The types of each immunity tag.
    immune: Vec<(&'a Tag, u128)>,
    burnable: u128,
}

impl<'a> Asked<'a> {
    fn new(tags: &'a RegistryTags, kinds: &[Kind]) -> Self {
        let mut immune = BTreeMap::<&str, u128>::new();
        for kind in kinds {
            *immune.entry(&kind.immune).or_default() |= kind.bit;
        }
        let immune = immune.into_iter();
        Self {
            suffocates: tags.get("causes_suffocation"),
            no_room: tags.get("prevent_mob_spawning_inside"),
            fire: tags.get("fire"),
            immune: immune
                .filter_map(|(tag, types)| Some((tags.get(tag)?, types)))
                .collect(),
            burnable: bits(kinds, |k| !k.fire_immune),
        }
    }

    fn of(&self, name: &str) -> Named {
        let is_in = |tag: Option<&Tag>| tag.is_some_and(|t| t.contains(name));
        let immune = self.immune.iter().filter(|(tag, _)| tag.contains(name));
        Named {
            suffocates: is_in(self.suffocates),
            no_room: is_in(self.no_room),
            burning: if is_in(self.fire) { self.burnable } else { 0 },
            immune: immune.fold(0, |set, (_, types)| set | types),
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
    tags: &RegistryTags,
) -> Option<Vec<Block>> {
    let set = |hex: &str| u128::from_str_radix(hex, 16).ok();
    let raw = raw
        .iter()
        .map(|b| Some((set(&b.on)?, set(&b.hurts)?, b.flags)))
        .collect::<Option<Vec<_>>>()?;
    let all = bits(kinds, |_| true);
    // The tags name blocks, so each block is looked up once for all of its states.
    let asked = Asked::new(tags, kinds);
    let named = blocks
        .block_names()
        .iter()
        .map(|name| asked.of(name))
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
