//! `vanilla:blocks`, the first-party provider of `loam:block-behaviour/api`: which state an item
//! places, how a block reacts to its neighbours, and what it needs to stand on.
//!
//! The rules are one module for each family of blocks, chosen by the Java class of a block
//! (`reports/block_classes.json`). `coverage.txt` lists every class with its family and, where
//! behaviour is still missing, the milestone that adds it; a test keeps the table complete.
//! Support rules of plants are the ones of world generation (`loam-vanilla-gen`), so there is
//! one source.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod data;
mod families;
mod family;
mod level;
mod look;

use std::path::Path;

use loam_world::behaviour::{BlockBehaviour, BlockView, Placed, Placement, Pos, Side, Traits};

pub use data::{Data, LoadError};
use family::family;
use level::World;

/// The vanilla blocks.
pub struct VanillaBlocks {
    data: Data,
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
        })
    }

    fn world<'a>(&'a self, view: &'a dyn BlockView) -> World<'a> {
        World {
            data: &self.data,
            view,
        }
    }
}

impl BlockBehaviour for VanillaBlocks {
    fn claims(&self, block: &str) -> bool {
        block.starts_with("minecraft:")
    }

    fn place(&self, view: &dyn BlockView, p: &Placement<'_>) -> Placed {
        let Some(blocks) = self.data.items.get(p.item) else {
            return Placed::NotMine;
        };
        family::place(self.world(view), blocks, p).map_or(Placed::Refused, Placed::Blocks)
    }

    fn update_shape(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        side: Side,
        neighbour: u32,
    ) -> u32 {
        let w = self.world(view);
        if state as usize >= w.data.states.len() || neighbour as usize >= w.data.states.len() {
            return state;
        }
        let rules = family(&w, state);
        let next = rules.update(&w, pos, state, side, neighbour);
        if !w
            .data
            .states
            .has(next, loam_vanilla_gen::features::flag::AIR)
            && !rules.survives(&w, pos, next)
        {
            return w.data.air;
        }
        next
    }

    fn traits(&self, state: u32) -> Traits {
        self.data.traits(state)
    }
}

impl VanillaBlocks {
    /// The family of a block, as `coverage.txt` names it: the Java class that picks its rules,
    /// or `plain`. `None` for an unknown block.
    #[must_use]
    pub fn family_of(&self, block: &str) -> Option<&'static str> {
        let state = self.data.states.default_state(block)?;
        let class = families::TABLE
            .iter()
            .find(|(class, _)| self.data.states.is_class(state, class));
        Some(class.map_or("plain", |(class, _)| class))
    }
}
