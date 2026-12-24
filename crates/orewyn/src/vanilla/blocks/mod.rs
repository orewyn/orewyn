//! `vanilla:blocks`, the first-party provider of `orewyn:block-behaviour/api`: which state an item
//! places, how a block reacts to its neighbours, and what it needs to stand on.
//!
//! The rules are one module for each family of blocks, chosen by the Java class of a block
//! (`reports/block_classes.json`). `coverage.txt` lists every class with its family and, where
//! behaviour is still missing, the milestone that adds it; a test keeps the table complete.
//! Support rules of plants are the ones of world generation (`crate::vanilla::worldgen`), so there is
//! one source.

mod data;
mod dispense;
mod families;
mod family;
mod level;
mod look;
mod sounds;
mod ticking;
mod vanilla;

use crate::vanilla::worldgen::features::flag;
use orewyn_shared::world::behaviour::{
    BlockBehaviour, BlockUse, BlockView, Dispensed, Effect, Fall, Held, ItemUse, Landing, Lid,
    LiveBlocks, Placed, Placement, Pos, Side, Sound, Traits, Used,
};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

pub use data::{Data, LoadError};
use families::fluid;
use families::growth::{self, Dice};
use family::family;
use ticking::Nowhere;
pub use vanilla::VanillaBlocks;

impl BlockBehaviour for VanillaBlocks {
    fn claims(&self, block: &str) -> bool {
        block.starts_with("minecraft:")
    }

    fn live(&self) -> Option<&dyn LiveBlocks> {
        self.live.as_deref()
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
        fluid::Fluid::of(&self.world(&Nowhere), state).map(fluid::Fluid::id)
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
        if let done @ Used::Done { .. } = families::cauldron::use_block(&w, used) {
            return done;
        }
        let state = w.get(used.pos);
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

    fn dispense(
        &self,
        view: &dyn BlockView,
        dispensed: &Dispensed<'_>,
        random: &mut TickRandom,
    ) -> Used {
        match dispensed.item {
            "minecraft:bone_meal" => self.bone_meal(view, &dispense::on_front(dispensed), random),
            _ => dispense::dispense(&self.world(view), dispensed),
        }
    }

    fn land(&self, view: &dyn BlockView, fall: &Fall, random: &mut TickRandom) -> Landing {
        families::falling::land(&self.world(view), fall, random)
    }

    fn slows_fall(&self, state: u32) -> Option<f64> {
        let name = self.known(state).then(|| self.data.states.name(state))?;
        match name {
            "minecraft:cobweb" => Some(0.05),
            "minecraft:powder_snow" => Some(1.5),
            _ => None,
        }
    }

    fn place_sound(&self, state: u32) -> Option<Sound> {
        self.data.sounds.place(state)
    }

    fn change_effect(&self, old: u32, new: u32) -> Option<Effect> {
        let w = self.world(&Nowhere);
        (self.known(old) && self.known(new))
            .then(|| sounds::change_effect(&w, &self.data.sounds, old, new))?
    }

    fn break_effect(&self, state: u32) -> Option<Effect> {
        let w = self.world(&Nowhere);
        self.known(state).then(|| sounds::break_effect(&w, state))?
    }

    fn lid(&self, state: u32, open: bool) -> Option<Lid> {
        let w = self.world(&Nowhere);
        self.known(state)
            .then(|| sounds::lid(&w, &self.data.sounds, state, open))?
    }

    fn traits(&self, state: u32) -> Traits {
        self.data.traits(state)
    }
}
