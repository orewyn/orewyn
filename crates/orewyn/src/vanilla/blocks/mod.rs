//! `vanilla:blocks`, the first-party provider of `orewyn:block-behaviour/api`: which state an item
//! places, how a block reacts to its neighbours, and what it needs to stand on. The rules are one
//! module for each family of blocks, chosen by the Java class of a block
//! (`reports/block_classes.json`). `coverage.txt` lists every class with its family and any missing
//! behaviour's milestone; a test keeps it complete. Plants stand by world generation's rules.

mod biomes;
mod by_state;
mod data;
mod dispense;
mod families;
mod family;
mod level;
mod lightning;
mod look;
mod parts;
mod sounds;
mod stamps;
mod ticking;
mod transform;
mod uses;
mod vanilla;
mod weather;

use orewyn_shared::world::behaviour::{
    BlockBehaviour, BlockUse, BlockView, Dispensed, Effect, Fall, Falls, HitBy, ItemUse, Landing,
    Lid, Lightning, LiveBlocks, Placed, Placement, Pos, Side, Sound, TakesHits, Traits, Used, Vary,
};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use crate::vanilla::worldgen::features::flag;
#[cfg(feature = "instance")]
pub(crate) use biomes::{BlockBiomes, read_biomes};
#[cfg(feature = "instance")]
pub(crate) use data::{BEHAVIOUR, BlockTables, COLLISION, LIGHT, read_report};
pub use data::{Data, LoadError};
use family::family;
pub use parts::LeftOut;
pub use vanilla::VanillaBlocks;

impl TakesHits for VanillaBlocks {
    fn projectile_struck(&self, view: &dyn BlockView, pos: Pos, by: &HitBy<'_>) -> Reaction {
        families::shot::struck(&self.world(view), pos, by)
    }
}

impl BlockBehaviour for VanillaBlocks {
    fn claims(&self, block: &str) -> bool {
        block.starts_with("minecraft:")
    }

    fn live(&self) -> Option<&dyn LiveBlocks> {
        self.live.as_deref()
    }

    fn is_inert(&self, state: u32) -> bool {
        self.known(state) && self.data.states.has(state, flag::AIR)
    }

    fn place(&self, view: &dyn BlockView, p: &Placement<'_>) -> Placed {
        self.placed(view, p)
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
        self.scheduled_ticked(view, pos, state, random)
    }

    fn ticks_randomly(&self, state: u32) -> bool {
        self.has_random_ticks(state)
    }

    fn random_tick(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        state: u32,
        random: &mut TickRandom,
    ) -> Reaction {
        self.random_ticked(view, pos, state, random)
    }

    fn rains_at(&self, view: &dyn BlockView, pos: Pos) -> bool {
        self.world(view).rains_at(pos)
    }

    fn falls_at(&self, view: &dyn BlockView, pos: Pos) -> Falls {
        self.world(view).falls_now(pos)
    }

    fn weather_tick(&self, view: &dyn BlockView, top: Pos, random: &mut TickRandom) -> Reaction {
        self.weathered(view, top, random)
    }

    fn lightning(
        &self,
        view: &dyn BlockView,
        pos: Pos,
        what: Lightning,
        r: &mut TickRandom,
    ) -> Reaction {
        lightning::strike(&self.world(view), pos, what, r)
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

    fn use_item(&self, view: &dyn BlockView, used: &ItemUse<'_>, _: &mut TickRandom) -> Used {
        self.used(view, used)
    }

    fn dispense(
        &self,
        view: &dyn BlockView,
        dispensed: &Dispensed<'_>,
        _: &mut TickRandom,
    ) -> Used {
        dispense::dispense(&self.world(view), dispensed)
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

    fn named_sound(&self, key: &str, volume: f32, pitch: f32) -> Option<Sound> {
        self.data.sounds.named(key, volume, (pitch, Vary::No))
    }

    fn place_sound(&self, state: u32) -> Option<Sound> {
        self.data.sounds.place(state, &self.data.states)
    }

    fn forms(&self, old: u32, new: u32) -> bool {
        self.forms_of(old, new)
    }

    fn change_effect(&self, old: u32, new: u32) -> Option<Effect> {
        self.effect_of_change(old, new)
    }

    fn break_effect(&self, state: u32) -> Option<Effect> {
        self.effect_of_break(state)
    }

    fn lid(&self, state: u32, open: bool) -> Option<Lid> {
        self.lid_of(state, open)
    }

    fn traits(&self, state: u32) -> Traits {
        self.data.traits(state)
    }
}
