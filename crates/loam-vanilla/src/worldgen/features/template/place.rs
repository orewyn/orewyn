//! `StructureTemplate.placeInWorld` during generation.

use std::sync::Arc;

use loam_world::Compound;

use super::entity;
use super::processor::Processor;
use super::settings::{PlaceRandom, Placement};
use super::shapes;
use super::{Block, Template};
use crate::worldgen::features::feature::Ctx;
use crate::worldgen::features::predicate::Dir;
use crate::worldgen::features::registry::{State, flag};
use crate::worldgen::features::survive::water_source;
use crate::worldgen::random::{LegacyRandom, RandomSource};

/// The neighbour order in which waterlogging looks for a source.
const SOURCE_ORDER: [Dir; 5] = [Dir::Up, Dir::North, Dir::East, Dir::South, Dir::West];

/// One block on its way into the world.
#[derive(Clone)]
pub(super) struct Info {
    /// The world position.
    pub(super) pos: [i32; 3],
    /// The position in the template.
    pub(super) relative: [i32; 3],
    /// The state, not turned yet.
    pub(super) state: State,
    pub(super) nbt: Option<Arc<Compound>>,
}

/// Places `template` with its origin at `at`; false for an empty template.
pub(in crate::worldgen::features) fn place(
    ctx: &mut Ctx,
    template: &Template,
    at: [i32; 3],
    placement: &Placement,
) -> bool {
    // The palette choice draws even when there is only one palette.
    let count = template.palettes.len().max(1) as i32;
    let palette = match placement.random {
        PlaceRandom::Decoration => ctx.random.next_int_bounded(count),
        PlaceRandom::Position => LegacyRandom::new(position_seed(at)).next_int_bounded(count),
    };
    let Some(blocks) = template.palettes.get(palette as usize) else {
        return false;
    };
    if blocks.is_empty() || template.size.iter().any(|&s| s < 1) {
        return false;
    }
    let processed = process(ctx, blocks, at, placement);
    let placed = set_blocks(ctx, &processed, placement);
    update_shapes(ctx, &placed);
    if !placement.known_shape {
        update_edges(ctx, &placed);
    }
    true
}

/// `Mth.getSeed(x, y, z)`.
pub(super) fn position_seed([x, y, z]: [i32; 3]) -> i64 {
    let seed = i64::from(x.wrapping_mul(3_129_871))
        ^ i64::from(z).wrapping_mul(116_129_781)
        ^ i64::from(y);
    let seed = seed
        .wrapping_mul(seed)
        .wrapping_mul(42_317_861)
        .wrapping_add(seed.wrapping_mul(11));
    seed >> 16
}

/// `processBlockInfos`: every processor over every block before the first one is set, then
/// what each does with the whole list.
fn process(ctx: &mut Ctx, blocks: &[Block], at: [i32; 3], placement: &Placement) -> Vec<Info> {
    let whole = placement
        .processors
        .iter()
        .any(Processor::needs_whole_piece);
    let mut original = Vec::with_capacity(blocks.len());
    let mut processed = Vec::with_capacity(blocks.len());
    for block in blocks {
        let turned = placement.transform(block.pos);
        let pos = [0, 1, 2].map(|i| at[i] + turned[i]);
        if !whole && !placement.allows(pos) {
            continue;
        }
        let start = Info {
            pos,
            relative: block.pos,
            state: block.state,
            nbt: block.nbt.clone(),
        };
        let done = placement
            .processors
            .iter()
            .try_fold(start.clone(), |info, p| p.process(ctx, info, placement));
        if let Some(info) = done {
            processed.push(info);
            original.push(start);
        }
    }
    for processor in placement.processors {
        processor.finish(ctx, at, &original, &mut processed, placement);
    }
    processed
}

/// Sets the blocks and keeps the water they were placed into; returns the positions set.
fn set_blocks(ctx: &mut Ctx, blocks: &[Info], placement: &Placement) -> Vec<[i32; 3]> {
    let mut placed = Vec::with_capacity(blocks.len());
    let mut sources = Vec::new();
    let mut to_fill = Vec::new();
    for info in blocks {
        let pos = info.pos;
        let [x, y, z] = pos;
        if !placement.allows(pos) {
            continue;
        }
        let previous = ctx.region.get(x, y, z);
        let was_water = water_source(ctx.region, previous);
        let was_source = ctx.region.has(x, y, z, flag::FLUID_SOURCE);
        let registry = &ctx.region.shared.registry;
        let state = registry.rotate(
            registry.mirror(info.state, placement.mirror),
            placement.rotation,
        );
        if info.nbt.is_some() {
            // A barrier first, so that no block entity stays from what was there.
            let barrier = registry.default_state("minecraft:barrier").unwrap_or(state);
            ctx.region.set(x, y, z, barrier);
        }
        if !ctx.region.set(x, y, z, state) {
            continue;
        }
        placed.push(pos);
        if let Some(nbt) = &info.nbt {
            entity::write(ctx, pos, state, nbt);
        }
        if !placement.waterlogging {
            continue;
        }
        if ctx.region.shared.registry.has(state, flag::FLUID_SOURCE) {
            sources.push(pos);
        } else if waterloggable(ctx, state) {
            if was_water {
                waterlog(ctx, pos);
            }
            if !was_source {
                to_fill.push(pos);
            }
        }
    }
    fill(ctx, to_fill, &sources);
    placed
}

/// Lets water flow into the placed blocks from sources the template did not bring.
fn fill(ctx: &mut Ctx, mut open: Vec<[i32; 3]>, locked: &[[i32; 3]]) {
    let mut filled = true;
    while filled && !open.is_empty() {
        filled = false;
        open.retain(|&pos| {
            let [x, y, z] = pos;
            let reached = water_source(ctx.region, ctx.region.get(x, y, z))
                || SOURCE_ORDER.iter().any(|dir| {
                    let next = dir.from(pos);
                    water_source(ctx.region, ctx.region.get(next[0], next[1], next[2]))
                        && !locked.contains(&next)
                });
            if reached {
                waterlog(ctx, pos);
                filled = true;
            }
            !reached
        });
    }
}

fn waterloggable(ctx: &Ctx, state: State) -> bool {
    ctx.region
        .shared
        .registry
        .has_property(state, "waterlogged")
}

fn waterlog(ctx: &mut Ctx, [x, y, z]: [i32; 3]) {
    let state = ctx.region.get(x, y, z);
    let wet = ctx
        .region
        .shared
        .registry
        .with(state, "waterlogged", "true");
    ctx.region.set(x, y, z, wet);
}

/// `updateShapeAtEdge` for the double plants of the sea: a half next to the template that has
/// lost its other half turns back into water.
///
/// ponytail: only tall seagrass, the one block that the ocean structures were seen to leave
/// behind. Upgrade path: the `updateShape` of every block along the edge.
fn update_edges(ctx: &mut Ctx, placed: &[[i32; 3]]) {
    for &pos in placed {
        for dir in SOURCE_ORDER {
            shapes::orphan(ctx.region, dir.from(pos));
        }
    }
}

/// The neighbour-shape updates that change a block of the feature templates: potent sulfur
/// takes its state from the blocks above and below it, and a spike its thickness.
///
/// Jigsaw pieces place with `knownShape`, so vanilla updates none of their blocks.
///
/// ponytail: a template placed without `knownShape` (the coded template pieces) needs the
/// `updateShape` of its other blocks added to `shapes`.
fn update_shapes(ctx: &mut Ctx, placed: &[[i32; 3]]) {
    for &pos in placed {
        let [x, y, z] = pos;
        let state = ctx.region.get(x, y, z);
        let registry = &ctx.region.shared.registry;
        let next = if registry.name(state) == "minecraft:potent_sulfur" {
            shapes::geyser(ctx.region, pos, state)
        } else if registry.has_property(state, "thickness") {
            shapes::spike(ctx.region, pos, state)
        } else {
            continue;
        };
        ctx.region.set(x, y, z, next);
    }
}

#[cfg(test)]
mod tests {
    use super::position_seed;

    #[test]
    fn position_seeds_follow_javas_int_and_long_arithmetic() {
        // Values printed by `Mth.getSeed` under Java 25.
        assert_eq!(position_seed([0, 0, 0]), 0);
        assert_eq!(position_seed([1, 2, 3]), -33_674_130_277_896);
        assert_eq!(position_seed([-5199, 40, -797]), -130_231_110_148_419);
    }
}
