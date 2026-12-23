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

use orewyn::events::Reaction;
use orewyn::satchel::blueprint::Blueprint;
use orewyn::satchel::cooldowns::Cooldowns;
use orewyn::prelude::*;
use orewyn::world::host::types::handles::WorldHandle as HostWorld;

use crate::game::Match;

/// The generator of the map: it stamps the blueprint into each chunk.
#[orewyn::plugin(id = "example:lanternfall")]
#[derive(Default)]
struct Lanternfall {
    map: Option<Blueprint>,
}

#[orewyn::handlers(id = "example:lanternfall")]
impl Lanternfall {}

#[orewyn::provides("orewyn:world-gen/api@0.1")]
impl Lanternfall {
    fn statuses(&mut self, _world: HostWorld) -> Result<Vec<u8>, String> {
        Ok(orewyn::baked::statuses())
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
        orewyn::baked::generate(map, &chunk, status)
    }

    fn dimension_types(&mut self, _world: HostWorld) -> Result<String, String> {
        Ok(orewyn::baked::DIMENSION_TYPES.into())
    }

    fn spawn(&mut self, _world: HostWorld, _seed: i64) -> Result<Vec<u8>, String> {
        Ok(orewyn::baked::spawn(map::WAITING))
    }
}

/// The ID of the game plugin, which its menu clicks carry.
const GAME: &str = "example:bedwars";

#[orewyn::plugin(id = "example:bedwars")]
#[derive(Default)]
struct Bedwars {
    game: Match,
    swings: Cooldowns<PlayerHandle>,
}

#[orewyn::handlers(id = "example:bedwars")]
impl Bedwars {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let Ok(world) = ctx.world(&event.world) else {
            return;
        };
        self.game.world = Some(world);
        self.game.enter(ctx, event.player);
    }

    #[orewyn::on_world("orewyn:world/player-left")]
    fn left(&mut self, _ctx: &mut Ctx, event: &WorldEvent) {
        self.game.fighters.remove(&event.player);
        self.swings.reset(&event.player);
    }

    #[orewyn::on("orewyn:player/dig")]
    fn dig(&mut self, _ctx: &mut Ctx, ev: &PlayerDig) -> Decisions<PlayerDig> {
        if self.game.may_break(ev.player, ev.block) {
            Decisions::new()
        } else {
            Decisions::new().cancel()
        }
    }

    /// The instance accepted the dig: a cancelled or refused one does not come here.
    #[orewyn::react("orewyn:player/dig")]
    fn dug(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerDig>) {
        if r.event.stage == DigStage::Finish {
            self.game.broke(ctx, r.event.block);
        }
    }

    #[orewyn::react("orewyn:player/use-on-block")]
    fn used(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerUseOnBlock>) {
        let ev = r.event;
        if ev.hand == Hand::Main && !self.game.open_shop(ctx, ev.player, ev.block) {
            self.game.place(ctx, ev.player, ev.block, ev.face);
        }
    }

    #[orewyn::react("orewyn:player/swing")]
    fn swung(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerSwing>) {
        self.game.swing(ctx, &mut self.swings, r.event.player);
    }

    #[orewyn::react("orewyn:player/move")]
    fn moved(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMove>) {
        self.game.moved(ctx, r.event);
    }

    #[orewyn::react("orewyn:player/menu-click")]
    fn clicked(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMenuClick>) {
        self.game.shop_click(ctx, r.event);
    }

    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        // The admin's `countdown-seconds`; five without one.
        let seconds: u64 = ctx.setting_as("countdown-seconds").unwrap_or(5);
        self.game.advance(ctx, seconds * 20);
        if ctx.tick() % 20 == 0 {
            self.game.income(ctx, ctx.tick() / 20);
        }
    }
}

orewyn::export!(Lanternfall, Bedwars);
