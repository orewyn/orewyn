//! `BlockState.updateShape` for the blocks that generation reaches, and
//! `LevelChunk.postProcessGeneration`: when a chunk becomes full, each block that generation
//! marked takes the shape its neighbours give it (`Block.updateFromNeighbourShapes`). Fluid
//! ticks at the marked positions belong to the running world, not to generation.

mod connect;

use super::feature::{mossy_has_faces, mossy_updated};
use super::predicate::Dir;
use super::region::Region;
use super::registry::{State, flag};
use super::survive::can_survive;

/// `BlockBehaviour.UPDATE_SHAPE_ORDER`.
const ORDER: [Dir; 6] = [
    Dir::West,
    Dir::East,
    Dir::North,
    Dir::South,
    Dir::Down,
    Dir::Up,
];

/// Updates the marked blocks of the chunk at `pos`, and forgets the marks.
pub fn promote(region: &mut Region, pos: (i32, i32)) {
    let Some(chunk) = region.chunk_mut(pos) else {
        return;
    };
    let marked = std::mem::take(&mut chunk.post_process);
    region.center = pos;
    for [x, y, z] in marked {
        let state = region.get(x, y, z);
        let updated = ORDER.into_iter().fold(state, |state, towards| {
            update_shape(region, state, [x, y, z], towards)
        });
        if updated != state {
            region.set(x, y, z, updated);
        }
    }
}

/// What the block `state` at `pos` becomes when its neighbour `towards` changes. Blocks whose
/// update only schedules a tick (leaves, sugar cane, cactus, falling blocks) stay as they are.
#[must_use]
// complexity: 23, from before the limit (#1446)
pub fn update_shape(region: &Region, state: State, pos: [i32; 3], towards: Dir) -> State {
    let reg = &region.shared.registry;
    if reg.has(state, flag::AIR) || reg.is_class(state, "LiquidBlock") {
        return state;
    }
    if let Some(next) = connect::update(region, state, pos, towards) {
        return next;
    }
    if reg.is_class(state, "DoublePlantBlock") {
        return double_plant(region, state, pos);
    }
    if reg.is_class(state, "MossyCarpetBlock") {
        if !can_survive(region, state, pos) {
            return removed(region, state);
        }
        let next = mossy_updated(region, state, pos, false);
        return if mossy_has_faces(region, next) {
            next
        } else {
            removed(region, state)
        };
    }
    if reg.is_class(state, "MultifaceBlock") {
        return multiface(region, state, pos, towards);
    }
    if reg.is_class(state, "VineBlock") {
        return if towards == Dir::Down {
            state
        } else {
            vine(region, state, pos)
        };
    }
    if reg.is_class(state, "SnowyBlock") {
        if towards != Dir::Up {
            return state;
        }
        let above = reg.name(region.get(pos[0], pos[1] + 1, pos[2]));
        let snowy = region.shared.blocks.contains("snow", above);
        return reg.with(state, "snowy", if snowy { "true" } else { "false" });
    }
    let breaks_at_once = ["VegetationBlock", "CarpetBlock", "SnowLayerBlock"]
        .iter()
        .any(|class| reg.is_class(state, class));
    if breaks_at_once && !can_survive(region, state, pos) {
        return removed(region, state);
    }
    state
}

/// What is left where a block breaks: its water, or air.
fn removed(region: &Region, state: State) -> State {
    let reg = &region.shared.registry;
    let block = if reg.get(state, "waterlogged") == Some("true") {
        "minecraft:water"
    } else {
        "minecraft:air"
    };
    reg.default_state(block).unwrap_or(state)
}

/// `DoublePlantBlock.updateShape`: a half without its other half breaks.
fn double_plant(region: &Region, state: State, [x, y, z]: [i32; 3]) -> State {
    let reg = &region.shared.registry;
    let lower = reg.get(state, "half") == Some("lower");
    let other = region.get(x, if lower { y + 1 } else { y - 1 }, z);
    let other_half = if lower { "upper" } else { "lower" };
    let whole = reg.block_index(other) == reg.block_index(state)
        && reg.get(other, "half") == Some(other_half);
    if whole && (!lower || can_survive(region, state, [x, y, z])) {
        state
    } else {
        removed(region, state)
    }
}

/// `MultifaceBlock.updateShape`: the face towards a support that is gone drops, and the block
/// with the last face.
fn multiface(region: &Region, state: State, pos: [i32; 3], towards: Dir) -> State {
    let reg = &region.shared.registry;
    if reg.get(state, towards.name()) != Some("true") || region.can_attach(pos, towards) {
        return state;
    }
    let state = reg.with(state, towards.name(), "false");
    if Dir::ALL
        .iter()
        .any(|d| reg.get(state, d.name()) == Some("true"))
    {
        state
    } else {
        removed(region, state)
    }
}

/// `VineBlock.getUpdatedState`: each face stays while its support, or the vine above with the
/// same face, does.
fn vine(region: &Region, mut state: State, [x, y, z]: [i32; 3]) -> State {
    let reg = &region.shared.registry;
    let above = region.get(x, y + 1, z);
    let same_above = reg.block_index(above) == reg.block_index(state);
    let mut any = false;
    for dir in Dir::ALL {
        if dir == Dir::Down || reg.get(state, dir.name()) != Some("true") {
            continue;
        }
        let hangs = dir != Dir::Up && same_above && reg.get(above, dir.name()) == Some("true");
        if region.can_attach([x, y, z], dir) || hangs {
            any = true;
        } else {
            state = reg.with(state, dir.name(), "false");
        }
    }
    if any { state } else { removed(region, state) }
}
