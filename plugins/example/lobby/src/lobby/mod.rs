//! `example:lobby`: what happens to a player on the island.

mod ambience;
mod board;
mod hud;
mod menu;

use alloc::collections::BTreeMap;
use alloc::format;
use alloc::vec::Vec;

use loam::kit::cooldowns::{Cooldowns, RateLimit, seconds};
use loam::kit::geom::{BlockPos, Vec3};
use loam::prelude::*;

use crate::layout::{BELL, BOARD, FALL_LINE, SPAWN};

/// What a decision noted for the next tick: a decision may not send anything.
enum Click {
    Board(PlayerHandle),
    Bell(PlayerHandle),
}

/// The lobby of one world.
#[loam::plugin(id = "example:lobby")]
pub struct Lobby {
    /// The players here, with where each one last was.
    players: BTreeMap<PlayerHandle, Vec3>,
    clicks: Vec<Click>,
    burst: Cooldowns<PlayerHandle>,
    bell: Option<RateLimit<()>>,
}

/// The feet of a `host:player/position` row: the world handle (8 bytes), then x, y and z.
fn feet(row: &[u8; 40]) -> Vec3 {
    let at = |i: usize| {
        let mut bytes = [0; 8];
        bytes.copy_from_slice(&row[i..i + 8]);
        f64::from_le_bytes(bytes)
    };
    Vec3::new(at(8), at(16), at(24))
}

/// Match worlds are empty, so the island's effects stay off there.
fn on_island(ctx: &Ctx) -> bool {
    !ctx.scope()
        .world()
        .is_some_and(|w| w.starts_with("example:match-"))
}

fn is(block: [i32; 3], at: BlockPos) -> bool {
    block == [at.x, at.y, at.z]
}

impl Lobby {
    /// Refreshes the players from the query and catches the ones who fell off.
    fn follow(&mut self, ctx: &mut Ctx) {
        if !on_island(ctx) {
            return;
        }
        let Some(here) = ctx.query("here") else {
            return;
        };
        let rows: Vec<(PlayerHandle, Vec3)> = here
            .players()
            .zip(here.column::<[u8; 40]>("host:player/position").iter())
            .map(|(player, row)| (player, feet(&row)))
            .collect();
        self.players = rows.into_iter().collect();
        let home = Vec3::new(SPAWN[0], SPAWN[1], SPAWN[2]);
        for (player, at) in &mut self.players {
            if at.y < FALL_LINE && ctx.teleport(*player, SPAWN, [0.0, 0.0]).is_ok() {
                *at = home;
                let _ = ctx.action_bar(*player, &Text::plain("The skyport catches you."));
            }
        }
    }
}

#[loam::handlers(id = "example:lobby")]
impl Lobby {
    #[loam::on_world("loam:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        // A match world is empty: float there rather than fall. The lobby's `game-mode`
        // applies again on the way back.
        if !on_island(ctx) {
            let _ = ctx.set_game_mode(event.player, GameMode::Spectator);
        }
        let Some(handle) = ctx.scope().world_handle() else {
            return;
        };
        let count = ctx.player_count(handle).unwrap_or(0);
        let _ = ctx.tell(
            event.player,
            &format!("Welcome to {}. {count} players here.", event.world),
        );
        if on_island(ctx) {
            self.players
                .insert(event.player, Vec3::new(SPAWN[0], SPAWN[1], SPAWN[2]));
            hud::welcome(ctx, event.player, count);
        }
    }

    #[loam::on_world("loam:world/player-left")]
    fn left(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if self.players.remove(&event.player).is_some() {
            hud::clear(ctx, event.player);
        }
        self.burst.reset(&event.player);
    }

    /// A swing lets off a burst of steam, once every three seconds.
    #[loam::react("loam:player/swing")]
    fn swung(&mut self, ctx: &mut Ctx, reaction: &Reaction<'_, PlayerSwing>) {
        let event = reaction.event;
        let Some(at) = self.players.get(&event.player).copied() else {
            return;
        };
        match self.burst.try_use(event.player, ctx.tick(), seconds(3)) {
            Ok(()) => ambience::burst(ctx, self.players.keys(), at),
            Err(left) => {
                let wait = left.div_ceil(seconds(1));
                let _ = ctx.action_bar(
                    event.player,
                    &Text::plain(format!("Boiler pressure building: {wait}s")),
                );
            }
        }
    }

    #[loam::on("loam:player/use-on-block")]
    fn used(&mut self, ctx: &mut Ctx, event: &PlayerUseOnBlock) -> Decisions<PlayerUseOnBlock> {
        if !on_island(ctx) {
            return Decisions::new();
        }
        if is(event.block, BOARD) {
            self.clicks.push(Click::Board(event.player));
        } else if is(event.block, BELL) {
            self.clicks.push(Click::Bell(event.player));
        }
        Decisions::new().cancel()
    }

    /// Nobody takes the island apart.
    #[loam::on("loam:player/dig")]
    fn dug(&mut self, ctx: &mut Ctx, _event: &PlayerDig) -> Decisions<PlayerDig> {
        if on_island(ctx) {
            Decisions::new().cancel()
        } else {
            Decisions::new()
        }
    }

    #[loam::react("loam:player/menu-click")]
    fn clicked(&mut self, ctx: &mut Ctx, reaction: &Reaction<'_, PlayerMenuClick>) {
        let event = reaction.event;
        if event.plugin == "example:lobby" {
            menu::click(ctx, event);
        }
    }

    /// The query gives the players of this world with where they stand, every tick.
    #[loam::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        self.follow(ctx);
        for click in core::mem::take(&mut self.clicks) {
            match click {
                Click::Board(player) => menu::open(ctx, player),
                Click::Bell(player) => {
                    let bell = self
                        .bell
                        .get_or_insert_with(|| RateLimit::new(3, seconds(20)));
                    if bell.try_use((), ctx.tick()) {
                        hud::bell(ctx, self.players.keys());
                    } else {
                        let _ = ctx.action_bar(player, &Text::plain("The bell is still ringing."));
                    }
                }
            }
        }
        ambience::tick(ctx, self.players.keys());
        hud::departure(ctx, self.players.keys());
    }
}
