//! The structure processors (`StructureProcessor`).

mod age;
mod parse;
mod rules;

use std::sync::Arc;

use orewyn_shared::world::Tag;

pub(in crate::vanilla::worldgen::features) use parse::parse_processors;
pub(in crate::vanilla::worldgen::features) use rules::Rule;

use super::place::{Info, position_seed};
use super::settings::{PlaceRandom, Placement};
use crate::vanilla::worldgen::features::blockset::BlockSet;
use crate::vanilla::worldgen::features::feature::Ctx;
use crate::vanilla::worldgen::features::heightmap::Heightmap;
use crate::vanilla::worldgen::features::registry::{State, StateRegistry, flag};
use crate::vanilla::worldgen::random::{LegacyRandom, PositionalFactory, RandomSource, shuffle};

/// A `StructureProcessor`.
pub(in crate::vanilla::worldgen::features) enum Processor {
    /// `block_ignore`: leaves these blocks of the template out.
    Ignore(&'static [&'static str]),
    /// `jigsaw_replacement`: a jigsaw becomes its final state.
    ReplaceJigsaws,
    /// `gravity`: each column follows the ground of a heightmap.
    Gravity { map: Heightmap, offset: i32 },
    /// `block_rot`: keeps each block (of `blocks`, or all) with a chance of `integrity`.
    Rot {
        integrity: f32,
        blocks: Option<BlockSet>,
    },
    /// `protected_blocks`: does not replace these world blocks.
    Protected(BlockSet),
    /// `rule`: replaces a block when its tests pass.
    Rules(Vec<Rule>),
    /// `capped`: the delegate changes at most `limit` blocks of the piece.
    Capped {
        delegate: Box<Processor>,
        limit: usize,
    },
    /// `block_age`: cracked, mossy and broken stone.
    Age { mossiness: f32 },
    /// `lava_submerged_block`: a block that is not full stays lava where lava was.
    LavaSubmerged,
    /// `blackstone_replace`: stone as blackstone, for portals in the Nether.
    Blackstone,
}

impl Processor {
    /// `evaluatesEntirePieceState`: it sees the whole piece, not only the chunk's part.
    pub(super) fn needs_whole_piece(&self) -> bool {
        matches!(self, Self::Capped { .. })
    }

    /// `processBlock`: the block to place, or `None` to skip it.
    pub(super) fn process(
        &self,
        ctx: &mut Ctx,
        mut info: Info,
        placement: &Placement,
    ) -> Option<Info> {
        let [x, y, z] = info.pos;
        match self {
            Self::Ignore(names) => {
                let name = ctx.region.shared.registry.name(info.state);
                (!names.contains(&name)).then_some(info)
            }
            Self::ReplaceJigsaws if placement.keep_jigsaws => Some(info),
            Self::ReplaceJigsaws => replace_jigsaw(&ctx.region.shared.registry, info),
            Self::Gravity { map, offset } => {
                info.pos[1] = ctx.region.height(*map, x, z) + offset + info.relative[1];
                Some(info)
            }
            Self::Rot { integrity, blocks } => {
                let affected = blocks
                    .as_ref()
                    .is_none_or(|b| b.contains(&ctx.region.shared, info.state));
                if !affected {
                    return Some(info);
                }
                let draw = match placement.random {
                    PlaceRandom::Decoration => ctx.random.next_float(),
                    PlaceRandom::Position => {
                        LegacyRandom::new(position_seed(info.pos)).next_float()
                    }
                };
                (draw <= *integrity).then_some(info)
            }
            Self::Protected(cannot) => {
                let found = ctx.region.get(x, y, z);
                (!cannot.contains(&ctx.region.shared, found)).then_some(info)
            }
            Self::Rules(rules) => Some(rules::apply(rules, ctx, info, placement)),
            Self::Capped { .. } => Some(info),
            Self::Age { mossiness } => {
                let mut random = LegacyRandom::new(position_seed(info.pos));
                info.state = age::aged(&ctx.region.shared, info.state, *mossiness, &mut random);
                Some(info)
            }
            Self::LavaSubmerged => {
                let registry = &ctx.region.shared.registry;
                let found = ctx.region.get(x, y, z);
                if registry.name(found) == "minecraft:lava"
                    && !registry.has(info.state, flag::FULL_COLLISION)
                {
                    info.state = found;
                }
                Some(info)
            }
            Self::Blackstone => {
                info.state = age::blackstone(&ctx.region.shared.registry, info.state);
                Some(info)
            }
        }
    }

    /// `finalizeProcessing`: only `capped` does something with the whole list.
    pub(super) fn finish(
        &self,
        ctx: &mut Ctx,
        at: [i32; 3],
        original: &[Info],
        processed: &mut [Info],
        placement: &Placement,
    ) {
        let Self::Capped { delegate, limit } = self else {
            return;
        };
        let max = (*limit).min(processed.len());
        if max < 1 {
            return;
        }
        let [x, y, z] = at;
        let mut random = LegacyRandom::new(ctx.region.seed)
            .fork_positional()
            .at(x, y, z);
        let mut indices: Vec<usize> = (0..processed.len()).collect();
        shuffle(&mut indices, &mut random);
        let mut replaced = 0;
        for index in indices {
            if replaced >= max {
                break;
            }
            let mut input = processed[index].clone();
            input.relative = original[index].pos;
            let Some(mut changed) = delegate.process(ctx, input, placement) else {
                continue;
            };
            changed.relative = processed[index].relative;
            if differs(&changed, &processed[index]) {
                replaced += 1;
                processed[index] = changed;
            }
        }
    }
}

fn differs(a: &Info, b: &Info) -> bool {
    a.pos != b.pos || a.state != b.state || a.nbt != b.nbt
}

/// `JigsawReplacementProcessor`.
fn replace_jigsaw(registry: &StateRegistry, mut info: Info) -> Option<Info> {
    if registry.name(info.state) != "minecraft:jigsaw" {
        return Some(info);
    }
    let Some(nbt) = info.nbt.as_ref().map(Arc::clone) else {
        return Some(info);
    };
    let text = match nbt.get("final_state") {
        Some(Tag::String(text)) => text.as_str(),
        _ => "minecraft:air",
    };
    let state: State = registry.parse(text)?;
    if registry.name(state) == "minecraft:structure_void" {
        return None;
    }
    info.state = state;
    info.nbt = None;
    Some(info)
}
