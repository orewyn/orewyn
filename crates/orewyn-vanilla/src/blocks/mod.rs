//! `vanilla:blocks`, the first-party provider of `orewyn:block-behaviour/api`: which state an item
//! places, how a block reacts to its neighbours, and what it needs to stand on.
//!
//! The rules are one module for each family of blocks, chosen by the Java class of a block
//! (`reports/block_classes.json`). `coverage.txt` lists every class with its family and, where
//! behaviour is still missing, the milestone that adds it; a test keeps the table complete.
//! Support rules of plants are the ones of world generation (`orewyn_vanilla::worldgen`), so there is
//! one source.

mod data;
mod families;
mod family;
mod level;
mod look;
mod ticking;

use std::path::Path;

use crate::worldgen::features::flag;
use orewyn_world::BiomeRegistry;
use orewyn_world::behaviour::{
    BlockBehaviour, BlockUse, BlockView, Fall, Held, ItemUse, Landing, Placed, Placement, Pos,
    Side, Traits, Used,
};
use orewyn_world::ticks::{Reaction, TickPriority, TickRandom};

pub use data::{Data, LoadError};
use families::fluid;
use families::growth::{self, Dice, Trees};
use family::family;
use level::World;
use ticking::Nowhere;

/// The vanilla blocks.
pub struct VanillaBlocks {
    data: Data,
    trees: Trees,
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
        })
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
        if !w.data.states.has(next, flag::AIR)
            && rules.breaks_unsupported()
            && !rules.survives(&w, pos, next)
            && !growth::breaks_later(&w, next)
        {
            return w.data.air;
        }
        next
    }

    fn on_place(&self, view: &dyn BlockView, pos: Pos, state: u32) -> Vec<(Pos, u32)> {
        self.changed(view, pos, state, true)
    }

    fn neighbour_changed(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        _source: Pos,
    ) -> Vec<(Pos, u32)> {
        self.changed(view, pos, state, false)
    }

    fn tick_after_update(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
    ) -> Option<(u32, TickPriority)> {
        if let Some((rules, cx)) = self.growth(view, pos, state) {
            return Some((rules.wants_tick(cx)?, TickPriority::Normal));
        }
        let w = self.world(view);
        family(&w, state).tick_after_update(&w, pos, state)
    }

    fn scheduled_tick(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        random: &mut TickRandom,
    ) -> Reaction {
        if let Some((rules, cx)) = self.growth(view, pos, state) {
            return rules.scheduled(cx, &mut Dice(random));
        }
        let w = self.world(view);
        family(&w, state).scheduled_tick(&w, pos, state, random)
    }

    fn ticks_randomly(&self, state: u32) -> bool {
        self.data.states.has(state, flag::LAVA)
            || self
                .growth(&Nowhere, [0, 0, 0], state)
                .is_some_and(|(rules, cx)| rules.ticks(&cx.w, state))
    }

    fn random_tick(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        random: &mut TickRandom,
    ) -> Reaction {
        if self.data.states.has(state, flag::LAVA) {
            return families::fire::lava::tick(&self.world(view), pos, random);
        }
        self.growth(view, pos, state)
            .map(|(rules, cx)| rules.random(cx, &mut Dice(random)))
            .unwrap_or_default()
    }

    fn fluid_of(&self, state: u32) -> Option<&'static str> {
        if !self.known(state) {
            return None;
        }
        // The fluid of a state does not depend on the world.
        let nowhere = Nowhere;
        fluid::Fluid::of(&self.world(&nowhere), state).map(fluid::Fluid::id)
    }

    fn fluid_tick_after_update(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
    ) -> Option<(u32, TickPriority)> {
        self.known(state)
            .then(|| fluid::tick_after_update(&self.world(view), pos, state))?
    }

    fn fluid_tick(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        _random: &mut TickRandom,
    ) -> Reaction {
        if !self.known(state) {
            return Reaction::default();
        }
        fluid::tick(&self.world(view), pos, state)
    }

    fn use_block(&self, view: &dyn BlockView, used: &BlockUse<'_>, _: &mut TickRandom) -> Used {
        let w = self.world(view);
        if let eye @ Used::Done { .. } = families::portal::use_eye(&w, used) {
            return eye;
        }
        let state = w.get(used.pos);
        // Doors and gates open; a lit candle goes out.
        match family(&w, state).clicked(&w, state, used.yaw) {
            None => families::fire::ignite::use_block(&w, used),
            Some(next) => Used::Done {
                reaction: Reaction {
                    blocks: vec![(used.pos, next)],
                    ..Reaction::default()
                },
                held: Held::Keep,
            },
        }
    }

    fn use_item(&self, view: &dyn BlockView, used: &ItemUse<'_>, random: &mut TickRandom) -> Used {
        if used.item == "minecraft:bone_meal" {
            return self.bone_meal(view, used, random);
        }
        let w = self.world(view);
        match fluid::use_item(&w, used) {
            Used::NotMine => families::fire::ignite::use_item(&w, used),
            done => done,
        }
    }

    fn land(&self, view: &dyn BlockView, fall: &Fall, random: &mut TickRandom) -> Landing {
        families::falling::land(&self.world(view), fall, random)
    }

    fn slows_fall(&self, state: u32) -> Option<f64> {
        if state as usize >= self.data.states.len() {
            return None;
        }
        match self.data.states.name(state) {
            "minecraft:cobweb" => Some(0.05),
            "minecraft:powder_snow" => Some(1.5),
            _ => None,
        }
    }

    fn traits(&self, state: u32) -> Traits {
        self.data.traits(state)
    }
}
