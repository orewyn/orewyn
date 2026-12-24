//! `SurfaceExtensions`: eroded badlands pillars and frozen ocean icebergs.

use crate::vanilla::worldgen::math::java;
use std::sync::Arc;

use crate::vanilla::worldgen::data::DataError;
use crate::vanilla::worldgen::math::floor;
use crate::vanilla::worldgen::noise::{Noise, NoiseStack};
use crate::vanilla::worldgen::random::{PositionalFactory, RandomSource, WorldFactory};
use crate::vanilla::worldgen::state::RandomState;
use crate::vanilla::worldgen::terrain::{Block, Cell, NoiseColumn};

/// Blocks of a chunk column that the frozen ocean step reads and writes.
pub trait BlockColumn {
    /// The block at `y`; air outside the chunk.
    fn get_block(&self, y: i32) -> Block;
    /// Sets the block at `y`, unless it is outside the build height or carved.
    fn set_block(&mut self, y: i32, block: Block);
}

/// `SurfaceExtensions`.
pub struct SurfaceExtensions {
    sea_level: i32,
    noise_random: WorldFactory,
    badlands_pillar: Arc<NoiseStack>,
    badlands_pillar_roof: Arc<NoiseStack>,
    badlands_surface: Arc<NoiseStack>,
    iceberg_pillar: Arc<NoiseStack>,
    iceberg_pillar_roof: Arc<NoiseStack>,
    iceberg_surface: Arc<NoiseStack>,
}

impl SurfaceExtensions {
    /// The extensions of a world.
    ///
    /// # Errors
    /// When a noise file is missing or malformed.
    pub fn new(state: &RandomState, sea_level: i32) -> Result<Self, DataError> {
        Ok(Self {
            sea_level,
            noise_random: *state.random(),
            badlands_pillar: state.noise("badlands_pillar")?,
            badlands_pillar_roof: state.noise("badlands_pillar_roof")?,
            badlands_surface: state.noise("badlands_surface")?,
            iceberg_pillar: state.noise("iceberg_pillar")?,
            iceberg_pillar_roof: state.noise("iceberg_pillar_roof")?,
            iceberg_surface: state.noise("iceberg_surface")?,
        })
    }

    /// `extendErodedBadlands`: raises pillars of solid blocks in an eroded badlands column.
    pub fn extend_eroded_badlands(&self, column: &mut NoiseColumn, x: i32, z: i32) {
        let (fx, fz) = (f64::from(x), f64::from(z));
        let pillar_buffer = (f64::from(self.badlands_surface.get3(fx, 0.0, fz)) * 8.25)
            .abs()
            .min(f64::from(
                self.badlands_pillar.get3(fx * 0.2, 0.0, fz * 0.2) * 15.0_f32,
            ));
        if pillar_buffer <= 0.0 {
            return;
        }
        let pillar_floor =
            (f64::from(self.badlands_pillar_roof.get3(fx * 0.75, 0.0, fz * 0.75)) * 1.5).abs();
        let extension_top =
            64.0 + (pillar_buffer * pillar_buffer * 2.5).min((pillar_floor * 50.0).ceil() + 24.0);
        let max_y = column.min_block_y + java::count(column.cells.len()) - 1;
        let start = floor(extension_top).min(max_y);
        if column.top_block_y() + 1 > start {
            return;
        }
        for y in (column.min_block_y..=start).rev() {
            match cell_at(column, y) {
                Cell::Solid => break,
                Cell::Block(b) if b.is_water() => return,
                Cell::Block(_) => {}
            }
        }
        let mut y = start;
        while y >= column.min_block_y && is_plain_air(&cell_at(column, y)) {
            let index = java::index(y - column.min_block_y);
            column.cells[index] = Cell::Solid;
            column.top_index_y = column.top_index_y.max(java::count(index));
            y -= 1;
        }
    }

    /// `extendFrozenOcean`: icebergs of packed ice and snow above and below the sea level.
    ///
    /// `melt_slightly` is `biome.shouldMeltFrozenOceanIcebergSlightly(seaLevel position)`.
    pub fn extend_frozen_ocean(
        &self,
        min_surface_level: i32,
        melt_slightly: impl FnOnce() -> bool,
        column: &mut dyn BlockColumn,
        x: i32,
        z: i32,
        height: i32,
    ) {
        let (fx, fz) = (f64::from(x), f64::from(z));
        let iceberg = (f64::from(self.iceberg_surface.get3(fx, 0.0, fz)) * 8.25)
            .abs()
            .min(f64::from(
                self.iceberg_pillar.get3(fx * 1.28, 0.0, fz * 1.28) * 15.0_f32,
            ));
        if iceberg <= 1.8 {
            return;
        }
        let roof =
            (f64::from(self.iceberg_pillar_roof.get3(fx * 1.17, 0.0, fz * 1.17)) * 1.5).abs();
        let mut top = (iceberg * iceberg * 1.2).min((roof * 40.0).ceil() + 14.0);
        if melt_slightly() {
            top -= 2.0;
        }
        if top <= 2.0 {
            return;
        }
        let sea = self.sea_level;
        let extension_bottom = f64::from(sea) - top - 7.0;
        top += f64::from(sea);
        let extension_top = top;
        let mut random = self.noise_random.at(x, 0, z);
        let max_snow_depth = 2 + random.next_int_bounded(4);
        let min_snow_height = sea + 18 + random.next_int_bounded(10);
        let mut snow_depth = 0;
        for y in (min_surface_level..=height.max(java::d2i(top) + 1)).rev() {
            let block = column.get_block(y);
            let hit =
                (block.is_air() && y < java::d2i(extension_top) && random.next_double() > 0.01)
                    || (block.is_water()
                        && y > java::d2i(extension_bottom)
                        && y < sea
                        && random.next_double() > 0.15);
            if hit {
                if snow_depth <= max_snow_depth && y > min_snow_height {
                    column.set_block(y, Block::new("minecraft:snow_block"));
                    snow_depth += 1;
                } else {
                    column.set_block(y, Block::new("minecraft:packed_ice"));
                }
            }
        }
    }
}

/// `NoiseColumn.getBlock`: air outside the column.
fn cell_at(column: &NoiseColumn, y: i32) -> Cell {
    let index = y - column.min_block_y;
    if index >= 0 && java::index(index) < column.cells.len() {
        column.cells[java::index(index)].clone()
    } else {
        Cell::Block(Block::air())
    }
}

/// `block == AIR`: the plain air block, not cave air.
fn is_plain_air(cell: &Cell) -> bool {
    matches!(cell, Cell::Block(b) if b.as_str() == "minecraft:air")
}
