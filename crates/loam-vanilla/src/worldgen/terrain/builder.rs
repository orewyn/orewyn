//! `ChunkTerrainBuilder.fillColumn`: turns a noise column into blocks.

use super::aquifer::Aquifer;
use super::buffer::ChunkBuffer;
use super::material::{MaterialContext, RuleEvaluator};
use super::{Block, Cell, NoiseColumn};
use crate::worldgen::carver::CarvingMask;

/// Whether a block holds a fluid (vanilla's `!getFluidState().isEmpty()`).
pub(super) fn has_fluid(block: &Block) -> bool {
    block.is("minecraft:water")
        || block.is("minecraft:lava")
        || block.as_str().contains("waterlogged=true")
}

/// `block.is(BlockTags.UNCARVABLE)`.
// ponytail: the tag is bedrock only in 26.4.1. Upgrade path: read `tags/block/uncarvable.json`.
fn uncarvable(block: &Block) -> bool {
    block.is("minecraft:bedrock")
}

/// Fills the column at `(block_x, block_z)` from `column`, as vanilla's `fillColumn` does.
#[allow(clippy::too_many_arguments, reason = "vanilla's own signature")]
pub fn fill_column(
    chunk: &mut ChunkBuffer,
    column: &NoiseColumn,
    block_x: i32,
    block_z: i32,
    carving: Option<&CarvingMask>,
    aquifer: &mut Aquifer,
    ctx: &mut MaterialContext,
    rules: &mut dyn RuleEvaluator,
) {
    ctx.update_xz(
        block_x,
        block_z,
        column.surface_gradient_x,
        column.surface_gradient_z,
    );
    let mut solid_above = 0;
    let mut fluid_height = i32::MIN;
    let mut next_ceiling = i32::MAX;
    let mut carved_top = false;
    let (lx, lz) = (block_x & 15, block_z & 15);
    for y in (0..=column.top_index_y).rev() {
        let block_y = column.block_y(y as usize);
        let in_range = block_y >= chunk.min_y() && block_y <= chunk.max_y();
        let carved = carving.is_some_and(|m| m.is_carved(lx, block_y, lz));
        let cell = &column.cells[y as usize];
        if cell.is_plain_air() {
            solid_above = 0;
            fluid_height = i32::MIN;
            carved_top &= carved;
        } else if let Cell::Block(fluid) = cell {
            if fluid_height == i32::MIN {
                fluid_height = block_y + 1;
            }
            if in_range {
                chunk.set(block_x, block_y, block_z, *fluid);
                if column.fluid_updates[y as usize] {
                    chunk.mark(block_x, block_y, block_z);
                }
            }
            carved_top &= carved;
        } else {
            if y <= next_ceiling {
                next_ceiling = column.ceiling_below_index(y as usize);
            }
            solid_above += 1;
            if !in_range {
                continue;
            }
            let below = y - next_ceiling + 1;
            ctx.update_y(solid_above, below, fluid_height, block_y);
            let mut block = rules.try_apply(ctx, block_x, block_y, block_z);
            if carved && !block.as_ref().is_some_and(uncarvable) {
                match aquifer.compute_substance(block_x, block_y, block_z, 0.0) {
                    c if c.is_plain_air() => {
                        carved_top |= solid_above == 1;
                        continue;
                    }
                    Cell::Block(b) => {
                        carved_top |= solid_above == 1;
                        chunk.set(block_x, block_y, block_z, b);
                        if aquifer.should_schedule_fluid_update() {
                            chunk.mark(block_x, block_y, block_z);
                        }
                        continue;
                    }
                    Cell::Solid => {}
                }
            }
            if carved_top {
                if block.as_ref().is_some_and(|b| b.is("minecraft:dirt")) {
                    ctx.update_y(1, below, fluid_height, block_y);
                    block = rules.try_apply(ctx, block_x, block_y, block_z);
                }
                carved_top = false;
            }
            if let Some(b) = block {
                if has_fluid(&b) {
                    chunk.mark(block_x, block_y, block_z);
                }
                chunk.set(block_x, block_y, block_z, b);
            }
        }
    }
}
