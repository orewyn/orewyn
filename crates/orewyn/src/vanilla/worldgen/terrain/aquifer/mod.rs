//! `Aquifer`: where noise leaves a gap, whether it is air, water or lava, and where the
//! walls of an underground pool stand.

mod config;
mod fluid;
mod maths;
mod nearest;
mod noise_based;
mod pressure;
#[cfg(test)]
mod tests;

pub use noise_based::{Config, NoiseBasedAquifer};

use crate::vanilla::worldgen::terrain::{Block, Cell};

/// A fluid level and the fluid below it (`Aquifer.FluidStatus`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FluidStatus {
    /// Blocks below this Y hold the fluid.
    pub fluid_level: i32,
    /// The fluid.
    pub fluid_type: Block,
}

impl FluidStatus {
    /// The block at `y`: the fluid below the level, else air.
    #[must_use]
    pub fn at(&self, y: i32) -> Block {
        if y < self.fluid_level {
            self.fluid_type
        } else {
            Block::air()
        }
    }
}

/// `Aquifer.FluidPicker`: the fluid where no aquifer reaches.
pub trait FluidPicker {
    /// The fluid at a position.
    fn compute_fluid(&self, x: i32, y: i32, z: i32) -> FluidStatus;

    /// The Y from which up the block at a position is always air.
    fn air_from_y(&self) -> i32 {
        i32::MAX
    }
}

/// The overworld's picker (`NoiseBasedChunkGenerator.createFluidPicker`): lava below
/// -54 or the sea level, whichever is lower, else the default fluid up to the sea level.
pub struct SeaFluidPicker {
    lava: FluidStatus,
    sea: FluidStatus,
}

impl SeaFluidPicker {
    /// A picker for a sea level and a default fluid.
    #[must_use]
    pub fn new(sea_level: i32, default_fluid: Block) -> Self {
        Self {
            lava: FluidStatus {
                fluid_level: -54,
                fluid_type: Block::lava(),
            },
            sea: FluidStatus {
                fluid_level: sea_level,
                fluid_type: default_fluid,
            },
        }
    }
}

impl FluidPicker for SeaFluidPicker {
    fn compute_fluid(&self, _x: i32, y: i32, _z: i32) -> FluidStatus {
        if y < (-54).min(self.sea.fluid_level) {
            self.lava.clone()
        } else {
            self.sea.clone()
        }
    }

    fn air_from_y(&self) -> i32 {
        self.sea.fluid_level
    }
}

/// An aquifer: the disabled one only separates solid from fluid.
pub enum Aquifer {
    /// `Aquifer.createDisabled`.
    Disabled(Box<dyn FluidPicker>),
    /// The noise based aquifer.
    Noise(Box<NoiseBasedAquifer>),
}

impl Aquifer {
    /// `computeSubstance`: solid, or the block that fills this gap.
    pub fn compute_substance(&mut self, x: i32, y: i32, z: i32, density: f64) -> Cell {
        match self {
            Self::Disabled(picker) => {
                if density > 0.0 {
                    Cell::Solid
                } else {
                    Cell::Block(picker.compute_fluid(x, y, z).at(y))
                }
            }
            Self::Noise(a) => a.compute_substance(x, y, z, density),
        }
    }

    /// The Y above which the block of a gap does not depend on how far the density is
    /// below zero.
    #[must_use]
    pub fn sign_only_above_y(&self) -> i32 {
        match self {
            Self::Disabled(_) => i32::MIN,
            Self::Noise(a) => a.skip_sampling_above_y(),
        }
    }

    /// Whether the last block needs a fluid update.
    #[must_use]
    pub fn should_schedule_fluid_update(&self) -> bool {
        match self {
            Self::Disabled(_) => false,
            Self::Noise(a) => a.should_schedule_fluid_update(),
        }
    }
}
