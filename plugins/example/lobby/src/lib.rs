//! The example lobby, written on the SDK: two plugins in one package.
//!
//! `example:lobby` runs at world scope and greets each player who enters
//! its world. `example:matches` runs at instance scope and sends each two
//! players who join to a temporary match world.
#![no_std]

use loam::prelude::*;

/// "Welcome to <world>. N players here." for each player who enters.
#[loam::plugin(id = "example:lobby")]
struct Lobby;

#[loam::handlers(id = "example:lobby")]
impl Lobby {
    #[loam::on_world("loam:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        let Some(handle) = ctx.scope().world_handle() else {
            return;
        };
        let count = ctx.player_count(handle).unwrap_or(0);
        let _ = ctx.tell(
            event.player,
            &format!("Welcome to {}. {count} players here.", event.world),
        );
    }
}

struct Match {
    name: String,
    handle: WorldHandle,
    players: Vec<PlayerHandle>,
    moved: bool,
    present: u32,
}

/// Two players who join go to a temporary world that unloads when both have left. The world is
/// a copy of the template that the `template` setting names, or void with no setting.
#[loam::plugin(id = "example:matches")]
#[derive(Default)]
struct Matches {
    waiting: Vec<PlayerHandle>,
    matches: Vec<Match>,
    next: u32,
}

#[loam::handlers(id = "example:matches")]
impl Matches {
    #[loam::on_world("loam:world/player-entered")]
    fn entered(&mut self, _ctx: &mut Ctx, event: &WorldEvent) {
        if event.other_world.is_empty() {
            self.waiting.push(event.player);
        }
    }

    #[loam::on_world("loam:world/player-left")]
    fn left(&mut self, _ctx: &mut Ctx, event: &WorldEvent) {
        if event.world.starts_with("example:match-") {
            for m in self.matches.iter_mut().filter(|m| m.name == event.world) {
                m.present = m.present.saturating_sub(1);
            }
        }
    }

    /// Pairs waiting players, moves them, and unloads finished matches.
    #[loam::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        while self.waiting.len() >= 2 {
            let players: Vec<PlayerHandle> = self.waiting.drain(..2).collect();
            self.next += 1;
            let name = format!("example:match-{}", self.next);
            let options = WorldOptions {
                template: ctx.setting("template"),
                ..WorldOptions::default()
            };
            if let Ok(handle) = ctx.create_world_from(&name, &options) {
                self.matches.push(Match {
                    name,
                    handle,
                    players,
                    moved: false,
                    present: 0,
                });
            }
        }
        for m in &mut self.matches {
            if !m.moved
                && m.players
                    .iter()
                    .all(|p| ctx.move_player(*p, m.handle).is_ok())
            {
                m.moved = true;
                m.present = u32::try_from(m.players.len()).unwrap_or(0);
            }
        }
        let (done, keep): (Vec<Match>, Vec<Match>) = core::mem::take(&mut self.matches)
            .into_iter()
            .partition(|m| m.moved && m.present == 0);
        self.matches = keep;
        for m in done {
            let _ = ctx.unload_world(m.handle);
        }
    }
}

loam::export!(Lobby, Matches);
