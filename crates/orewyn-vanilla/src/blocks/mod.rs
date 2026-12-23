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

use std::path::Path;

use orewyn_world::behaviour::{
    BlockBehaviour, BlockUse, BlockView, Held, ItemUse, Placed, Placement, Pos, Side, Traits, Used,
};
use orewyn_world::ticks::{Reaction, TickPriority, TickRandom};

pub use data::{Data, LoadError};
use families::growth::{self, Cx, Dice, Trees};
use family::family;
use level::World;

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

    fn world<'a>(&'a self, view: &'a dyn BlockView) -> World<'a> {
        World {
            data: &self.data,
            view,
        }
    }

    /// The growth rules of a state, and what they read.
    fn growth<'a>(
        &'a self,
        view: &'a dyn BlockView,
        pos: Pos,
        state: u32,
    ) -> Option<(&'static dyn growth::Growth, Cx<'a>)> {
        if state as usize >= self.data.states.len() {
            return None;
        }
        let w = self.world(view);
        let rules = growth::rules(&w, state)?;
        let cx = Cx {
            w,
            trees: &self.trees,
            pos,
            state,
        };
        Some((rules, cx))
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
            .has(next, crate::worldgen::features::flag::AIR)
            && rules.breaks_unsupported()
            && !rules.survives(&w, pos, next)
            && !growth::breaks_later(&w, next)
        {
            return w.data.air;
        }
        next
    }

    fn tick_after_update(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
    ) -> Option<(u32, TickPriority)> {
        let (rules, cx) = self.growth(view, pos, state)?;
        let delay = rules.wants_tick(cx)?;
        Some((delay, TickPriority::Normal))
    }

    fn scheduled_tick(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        random: &mut TickRandom,
    ) -> Reaction {
        self.growth(view, pos, state)
            .map(|(rules, cx)| rules.scheduled(cx, &mut Dice(random)))
            .unwrap_or_default()
    }

    fn use_item(&self, view: &dyn BlockView, used: &ItemUse<'_>, random: &mut TickRandom) -> Used {
        let Some((pos, ..)) = used.clicked else {
            return Used::NotMine;
        };
        let state = view.state(pos).unwrap_or(self.data.air);
        if used.item != "minecraft:bone_meal" || state as usize >= self.data.states.len() {
            return Used::NotMine;
        }
        let cx = Cx {
            w: self.world(view),
            trees: &self.trees,
            pos,
            state,
        };
        growth::bonemeal(cx, &mut Dice(random)).map_or(Used::NotMine, |reaction| Used::Done {
            reaction,
            held: Held::UseOne,
        })
    }

    fn ticks_randomly(&self, state: u32) -> bool {
        struct Empty;
        impl BlockView for Empty {
            fn state(&self, _: Pos) -> Option<u32> {
                None
            }
        }
        self.growth(&Empty, [0, 0, 0], state)
            .is_some_and(|(rules, cx)| rules.ticks(&cx.w, state))
    }

    fn random_tick(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        random: &mut TickRandom,
    ) -> Reaction {
        self.growth(view, pos, state)
            .map(|(rules, cx)| rules.random(cx, &mut Dice(random)))
            .unwrap_or_default()
    }

    fn use_block(&self, view: &dyn BlockView, used: &BlockUse<'_>, _: &mut TickRandom) -> Used {
        let w = self.world(view);
        let state = w.get(used.pos);
        match family(&w, state).clicked(&w, state, used.yaw) {
            None => Used::NotMine,
            Some(next) => Used::Done {
                reaction: Reaction {
                    blocks: vec![(used.pos, next)],
                    ..Reaction::default()
                },
                held: Held::Keep,
            },
        }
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
        let row = self.data.families.of(state);
        Some(row.map_or("plain", |(class, _)| class))
    }
}
