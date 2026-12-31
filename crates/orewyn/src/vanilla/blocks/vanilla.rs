//! The provider and how it is loaded.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use orewyn_shared::world::BiomeRegistry;
use orewyn_shared::world::behaviour::{BlockView, LiveBlocks, Placed, Placement};
use orewyn_shared::world::behaviour::{Pistons, Pushing, Signals};

use crate::vanilla::blocks::LeftOut;
use crate::vanilla::blocks::data::{BlockTables, Data, LoadError};
use crate::vanilla::blocks::families;
use crate::vanilla::blocks::family;
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::ticking::Nowhere;
use crate::vanilla::worldgen::features::{Library, flag, library_of};

/// The vanilla blocks.
pub struct VanillaBlocks {
    pub(super) data: Data,
    /// The tree features of world generation.
    pub(super) trees: Arc<Library>,
    /// `data/vanilla/<version>`, which jigsaw blocks read pools and templates from.
    pub(super) data_dir: PathBuf,
    /// The hooks of the blocks that change the world themselves.
    pub(super) live: Option<Arc<dyn LiveBlocks>>,
    /// The parts of vanilla survival that the blocks take part in.
    pub(super) left_out: LeftOut,
}

impl VanillaBlocks {
    /// Reads the reports and tags of `data/vanilla/<version>`.
    ///
    /// # Errors
    ///
    /// Fails if a report is missing or has another shape.
    pub fn load(vanilla_dir: &Path) -> Result<Self, LoadError> {
        let content = orewyn_datapack::Content::vanilla(vanilla_dir);
        let content = content.map_err(|e| LoadError::File {
            path: vanilla_dir.to_path_buf(),
            reason: e.to_string(),
        })?;
        Self::load_with(vanilla_dir, &content.tags)
    }

    /// Like [`load`](Self::load), with the tags of `tags`.
    ///
    /// # Errors
    ///
    /// As [`load`](Self::load).
    pub fn load_with(vanilla_dir: &Path, tags: &orewyn_datapack::Tags) -> Result<Self, LoadError> {
        Self::from_tables(vanilla_dir, tags, BlockTables::read(vanilla_dir)?)
    }

    /// Like [`load_with`](Self::load_with), with the tables of the reports read before.
    pub(crate) fn from_tables(
        vanilla_dir: &Path,
        tags: &orewyn_datapack::Tags,
        tables: BlockTables,
    ) -> Result<Self, LoadError> {
        // Read first and held, so that `Data` finds it and does not make another.
        let trees = library_of(vanilla_dir, tags)?;
        Ok(Self {
            data: Data::from_tables(vanilla_dir, tags, tables)?,
            trees,
            data_dir: vanilla_dir.to_path_buf(),
            live: None,
            left_out: LeftOut::default(),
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

    /// What players hear and see of pistons.
    #[must_use]
    pub fn pistons(&self) -> Option<Pistons> {
        self.data.sounds.pistons()
    }

    /// What players hear of note blocks, bells and copper bulbs.
    #[must_use]
    pub fn signals(&self) -> Option<Signals> {
        self.data.sounds.signals()
    }

    /// Vanilla's ordinal of the instrument that a note block takes from a state.
    #[must_use]
    pub fn instrument(&self, state: u32) -> u8 {
        let states = &self.data.states;
        if state as usize >= states.len() {
            return 0;
        }
        (0..5).fold(0, |ordinal, bit| {
            let set = states.has(state, 1 << (flag::INSTRUMENT_SHIFT + bit));
            ordinal | u8::from(set) << bit
        })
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
        self.data.climates = (0..u32::try_from(biomes.len()).unwrap_or(u32::MAX))
            .map(|id| {
                let name = biomes.name(id)?;
                self.data.biome_climates.get(name).copied()
            })
            .collect();
        self
    }

    pub(super) fn placed(&self, view: &dyn BlockView, p: &Placement<'_>) -> Placed {
        let Some(blocks) = self.data.items.get(p.item) else {
            return Placed::NotMine;
        };
        family::place(self.world(view), blocks, p).map_or(Placed::Refused, Placed::Blocks)
    }

    pub(super) fn forms_of(&self, old: u32, new: u32) -> bool {
        let w = self.world(&Nowhere);
        self.known(old) && self.known(new) && families::forms(&w, old, new)
    }

    pub(super) fn world<'a>(&'a self, view: &'a dyn BlockView) -> World<'a> {
        World {
            data: &self.data,
            view,
        }
    }
}
