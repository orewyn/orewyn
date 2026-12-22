//! `StructureTemplate.placeInWorld` during generation.

use super::processor::Processor;
use super::shapes;
use super::{Block, Template};
use crate::worldgen::features::feature::Ctx;
use crate::worldgen::features::predicate::Dir;
use crate::worldgen::features::registry::{State, flag};
use crate::worldgen::features::survive::water_source;
use crate::worldgen::random::RandomSource;
use crate::worldgen::structure::Rotation;

/// The neighbour order in which waterlogging looks for a source.
const SOURCE_ORDER: [Dir; 5] = [Dir::Up, Dir::North, Dir::East, Dir::South, Dir::West];

/// `StructurePlaceSettings` as features fill it in.
pub(in crate::worldgen::features) struct Placement<'a> {
    pub(in crate::worldgen::features) rotation: Rotation,
    /// The inclusive corners outside which nothing is placed.
    pub(in crate::worldgen::features) bounds: Option<([i32; 3], [i32; 3])>,
    pub(in crate::worldgen::features) processors: &'a [Processor],
}

impl Placement<'_> {
    fn allows(&self, pos: [i32; 3]) -> bool {
        self.bounds
            .is_none_or(|(min, max)| (0..3).all(|i| (min[i]..=max[i]).contains(&pos[i])))
    }
}

/// Places `template` with its origin at `at`; false for an empty template.
pub(in crate::worldgen::features) fn place(
    ctx: &mut Ctx,
    template: &Template,
    at: [i32; 3],
    placement: &Placement,
) -> bool {
    // The palette choice draws even when there is only one palette.
    ctx.random.next_int_bounded(1);
    if template.blocks.is_empty() || template.size.iter().any(|&s| s < 1) {
        return false;
    }
    let processed = process(ctx, template, at, placement);
    let placed = set_blocks(ctx, &processed);
    update_shapes(ctx, &placed);
    true
}

/// Runs every processor over every block before the first one is set.
fn process(ctx: &mut Ctx, template: &Template, at: [i32; 3], placement: &Placement) -> Vec<Block> {
    let mut processed = Vec::with_capacity(template.blocks.len());
    for block in &template.blocks {
        let turned = placement.rotation.apply(block.pos);
        let pos = [0, 1, 2].map(|i| at[i] + turned[i]);
        if !placement.allows(pos) {
            continue;
        }
        let state = placement
            .processors
            .iter()
            .try_fold(block.state, |state, p| p.process(ctx, pos, state));
        if let Some(state) = state {
            let state = ctx.region.shared.registry.rotate(state, placement.rotation);
            processed.push(Block { pos, state });
        }
    }
    processed
}

/// Sets the blocks and keeps the water they were placed into; returns the positions set.
fn set_blocks(ctx: &mut Ctx, blocks: &[Block]) -> Vec<[i32; 3]> {
    let mut placed = Vec::with_capacity(blocks.len());
    let mut sources = Vec::new();
    let mut to_fill = Vec::new();
    for &Block { pos, state } in blocks {
        let [x, y, z] = pos;
        let previous = ctx.region.get(x, y, z);
        let was_water = water_source(ctx.region, previous);
        let was_source = ctx.region.has(x, y, z, flag::FLUID_SOURCE);
        if !ctx.region.set(x, y, z, state) {
            continue;
        }
        placed.push(pos);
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

/// The neighbour-shape updates that change a block of the feature templates: potent sulfur
/// takes its state from the blocks above and below it, and a spike its thickness.
///
/// ponytail: other blocks that react to their neighbours, inside the template or along its
/// edge, need their `updateShape` added to `shapes`.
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
