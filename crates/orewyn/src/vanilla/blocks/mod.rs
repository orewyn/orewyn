//! `vanilla:blocks`, the first-party provider of `orewyn:block-behaviour/api`: which state an item
//! places, how a block reacts to its neighbours, and what it needs to stand on.
//!
//! The rules are one module for each family of blocks, chosen by the Java class of a block
//! (`reports/block_classes.json`). `coverage.txt` lists every class with its family and, where
//! behaviour is still missing, the milestone that adds it; a test keeps the table complete.
//! The support rules of plants are world generation's (`crate::vanilla::worldgen`): one source.

mod biomes;
mod data;
mod dispense;
mod families;
mod family;
mod level;
mod look;
mod sounds;
mod ticking;
mod transform;
mod uses;
mod vanilla;
mod weather;

use orewyn_shared::world::behaviour::{
    BlockBehaviour, BlockUse, BlockView, Dispensed, Effect, Fall, ItemUse, Landing, Lid,
    LiveBlocks, Placed, Placement, Pos, Side, Sound, Traits, Used, Vary,
};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use crate::vanilla::worldgen::features::flag;

pub use data::{Data, LoadError};
use families::{eyeblossom, growth::Dice};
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
        self.shaped(view, pos, state, side, neighbour)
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
            || family(&self.world(&Nowhere), state).ticks_randomly()
            || self.lit_ore(state)
            || (self.known(state) && eyeblossom::potted(&self.world(&Nowhere), state))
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
        if self.lit_ore(state) {
            return self.put_out(view, pos, state);
        }
        if self.known(state) && eyeblossom::potted(&self.world(view), state) {
            return eyeblossom::turn_potted(&self.world(view), pos, state, random);
        }
        self.grow_or_age(view, pos, state, random)
    }

    fn rains_at(&self, view: &dyn BlockView, pos: Pos) -> bool {
        self.world(view).rains_at(pos)
    }

    fn weather_tick(&self, view: &dyn BlockView, top: Pos, random: &mut TickRandom) -> Reaction {
        weather::tick(&self.world(view), top, random)
    }

    fn fluid_of(&self, state: u32) -> Option<&'static str> {
        self.fluid_id(state)
    }

    fn fluid_tick_after_update(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
    ) -> Option<(u32, TickPriority)> {
        self.flow_due(view, pos, state)
    }

    fn fluid_tick(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        _random: &mut TickRandom,
    ) -> Reaction {
        self.flow(view, pos, state)
    }

    fn blown(&self, view: &dyn BlockView, pos: Pos, _state: u32) -> Reaction {
        families::fire::ignite::blow_out(&self.world(view), pos)
    }

    fn use_block(
        &self,
        view: &dyn BlockView,
        used: &BlockUse<'_>,
        random: &mut TickRandom,
    ) -> Used {
        self.clicked(view, used, random)
    }

    fn use_item(&self, view: &dyn BlockView, used: &ItemUse<'_>, random: &mut TickRandom) -> Used {
        self.used(view, used, random)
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
        families::falling::slows(self.known(state).then(|| self.data.states.name(state))?)
    }

    fn blast_resistance(&self, state: u32) -> Option<f32> {
        self.data.blast_resistance(state)
    }

    fn is_explosive(&self, state: u32) -> bool {
        self.data.states.is_class(state, "TntBlock")
    }

    fn explosion_sounds(&self) -> Option<[Sound; 2]> {
        self.data.sounds.explosions()
    }

    fn explosion_fire(&self, view: &dyn BlockView, pos: Pos) -> Option<u32> {
        families::fire::for_explosion(&self.world(view), pos)
    }

    fn punched(&self, view: &dyn BlockView, pos: Pos, random: &mut TickRandom) -> Option<Reaction> {
        families::egg::teleport(&self.world(view), pos, random)
    }

    fn named_sound(&self, key: &str, volume: f32, pitch: f32) -> Option<Sound> {
        self.data.sounds.named(key, volume, (pitch, Vary::No))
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
