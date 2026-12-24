//! The provider and how it is loaded.

use std::path::Path;
use std::sync::Arc;

use orewyn_shared::world::BiomeRegistry;
use orewyn_shared::world::behaviour::{BlockView, LiveBlocks};
use orewyn_shared::world::behaviour::{Pushing, Sound};

use crate::vanilla::blocks::data::{Data, LoadError};
use crate::vanilla::blocks::families::growth::Trees;
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::flag;

/// The vanilla blocks.
pub struct VanillaBlocks {
    pub(super) data: Data,
    pub(super) trees: Trees,
    /// The hooks of the blocks that change the world themselves.
    pub(super) live: Option<Arc<dyn LiveBlocks>>,
}

impl VanillaBlocks {
    /// Reads the reports and tags of `data/vanilla/<version>`.
    ///
    /// # Errors
    ///
    /// Fails if a report is missing or has another shape.
    pub fn load(vanilla_dir: &Path) -> Result<Self, LoadError> {
        Ok(Self {
            data: Data::load(vanilla_dir)?,
            trees: Trees::load(vanilla_dir)?,
            live: None,
        })
    }

    /// Runs the hooks of `live` for the blocks that change the world themselves, such as
    /// redstone.
    #[must_use]
    pub fn with_live(mut self, live: Arc<dyn LiveBlocks>) -> Self {
        self.live = Some(live);
        self
    }

    /// How a piston meets `state`.
    #[must_use]
    pub fn pushing(&self, state: u32) -> Pushing {
        self.data
            .pushing
            .get(state as usize)
            .copied()
            .unwrap_or_default()
    }

    /// The sounds of a piston that extends and one that contracts.
    #[must_use]
    pub fn piston_sounds(&self) -> Option<[Sound; 2]> {
        self.data.sounds.piston()
    }

    /// Whether a state carries redstone power, and the faces that hold a block: bit
    /// `6 * support + face`, with faces down, up, north, south, west, east and supports full,
    /// rigid, centre.
    #[must_use]
    pub fn redstone_shape(&self, state: u32) -> (bool, u32) {
        let states = &self.data.states;
        if state as usize >= states.len() {
            return (false, 0);
        }
        let faces = |shift: u32| (0..6).filter(move |f| states.has(state, 1 << (shift + f)));
        let sturdy = [flag::STURDY_SHIFT, flag::RIGID_SHIFT, flag::CENTER_SHIFT]
            .iter()
            .zip([0, 6, 12])
            .flat_map(|(&shift, row)| faces(shift).map(move |f| row + f))
            .fold(0, |bits, bit| bits | 1 << bit);
        (states.has(state, flag::CONDUCTOR), sturdy)
    }

    /// Knows the biomes by their IDs in `biomes`, for the rules that depend on one.
    #[must_use]
    pub fn with_biomes(mut self, biomes: &BiomeRegistry) -> Self {
        self.data.humid = (0..u32::try_from(biomes.len()).unwrap_or(u32::MAX))
            .map(|id| {
                let name = biomes.name(id);
                name.is_some_and(|n| self.data.humid_biomes.contains(n))
            })
            .collect();
        self
    }

    pub(super) fn world<'a>(&'a self, view: &'a dyn BlockView) -> World<'a> {
        World {
            data: &self.data,
            view,
        }
    }
}
