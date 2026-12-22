//! Bed Wars on "Lanternfall": two plugins in one package.
//!
//! `example:lanternfall` generates the map, which is part of the package. `example:bedwars` runs
//! the match, at world scope: one match in each world where the admin enables it.
#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod build;
mod combat;
mod game;
mod map;
mod rules;
mod shop;

use loam::events::Reaction;
use loam::kit::blueprint::Blueprint;
use loam::kit::cooldowns::Cooldowns;
use loam::prelude::*;
use loam::world::host::types::handles::WorldHandle as HostWorld;

use crate::game::Match;

/// The generator of the map: it stamps the blueprint into each chunk.
#[loam::plugin(id = "example:lanternfall")]
#[derive(Default)]
struct Lanternfall {
    map: Option<Blueprint>,
}

#[loam::handlers(id = "example:lanternfall")]
impl Lanternfall {}

#[loam::provides("loam:world-gen/api@0.1")]
impl Lanternfall {
    fn statuses(&mut self, _world: HostWorld) -> Result<Vec<u8>, String> {
        Ok(loam::baked::statuses())
    }

    fn generate(
        &mut self,
        _world: HostWorld,
        _seed: i64,
        chunk: Vec<u8>,
        status: u8,
        _neighbours: Vec<u8>,
    ) -> Result<Vec<u8>, String> {
        let map = self.map.get_or_insert_with(map::blueprint);
        loam::baked::generate(map, &chunk, status)
    }

    fn dimension_types(&mut self, _world: HostWorld) -> Result<String, String> {
        Ok(loam::baked::DIMENSION_TYPES.into())
    }

    fn spawn(&mut self, _world: HostWorld, _seed: i64) -> Result<Vec<u8>, String> {
        Ok(loam::baked::spawn(map::WAITING))
    }
}

/// The ID of the game plugin, which its menu clicks carry.
const GAME: &str = "example:bedwars";

#[loam::plugin(id = "example:bedwars")]
#[derive(Default)]
struct Bedwars {
    game: Match,
    swings: Cooldowns<PlayerHandle>,
}

#[loam::handlers(id = "example:bedwars")]
impl Bedwars {
    #[loam::on_world("loam:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let Ok(world) = ctx.world(&event.world) else {
            return;
        };
        self.game.world = Some(world);
        self.game.enter(ctx, event.player);
    }

    #[loam::on_world("loam:world/player-left")]
    fn left(&mut self, _ctx: &mut Ctx, event: &WorldEvent) {
        self.game.fighters.remove(&event.player);
        self.swings.reset(&event.player);
    }

    #[loam::on("loam:player/dig")]
    fn dig(&mut self, _ctx: &mut Ctx, ev: &PlayerDig) -> Decisions<PlayerDig> {
        if self.game.may_break(ev.player, ev.block) {
            Decisions::new()
        } else {
            Decisions::new().cancel()
        }
    }

    /// The instance accepted the dig: a cancelled or refused one does not come here.
    #[loam::react("loam:player/dig")]
    fn dug(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerDig>) {
        if r.event.stage == DigStage::Finish {
            self.game.broke(ctx, r.event.block);
        }
    }

    #[loam::react("loam:player/use-on-block")]
    fn used(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerUseOnBlock>) {
        let ev = r.event;
        if ev.hand == Hand::Main && !self.game.open_shop(ctx, ev.player, ev.block) {
            self.game.place(ctx, ev.player, ev.block, ev.face);
        }
    }

    #[loam::react("loam:player/swing")]
    fn swung(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerSwing>) {
        self.game.swing(ctx, &mut self.swings, r.event.player);
    }

    #[loam::react("loam:player/move")]
    fn moved(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMove>) {
        self.game.moved(ctx, r.event);
    }

    #[loam::react("loam:player/menu-click")]
    fn clicked(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMenuClick>) {
        self.game.shop_click(ctx, r.event);
    }

    #[loam::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        // The admin's `countdown-seconds`; five without one.
        let seconds: u64 = ctx.setting_as("countdown-seconds").unwrap_or(5);
        self.game.advance(ctx, seconds * 20);
        if ctx.tick() % 20 == 0 {
            self.game.income(ctx, ctx.tick() / 20);
        }
    }
}

loam::export!(Lanternfall, Bedwars);
