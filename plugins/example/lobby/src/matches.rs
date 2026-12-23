//! `example:matches`: the players on the dock's list go, two at a time, to a temporary world.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn::prelude::*;

use crate::layout::BOARDING_LAMP;

struct Match {
    name: String,
    handle: WorldHandle,
    players: Vec<PlayerHandle>,
    moved: bool,
    present: u32,
}

/// Two players on the boarding list go to a temporary world that unloads when both have left.
/// The world is a copy of the template that the `template` setting names, or empty without it.
#[orewyn::plugin(id = "example:matches")]
#[derive(Default)]
pub struct Matches {
    clicked: Vec<PlayerHandle>,
    waiting: Vec<PlayerHandle>,
    matches: Vec<Match>,
    next: u32,
}

#[orewyn::handlers(id = "example:matches")]
impl Matches {
    /// A decision may not send messages, so it only notes the click for the next tick.
    #[orewyn::on("orewyn:player/use-on-block")]
    fn used(&mut self, _ctx: &mut Ctx, event: &PlayerUseOnBlock) -> Decisions<PlayerUseOnBlock> {
        let [x, y, z] = event.block;
        if (x, y, z) == (BOARDING_LAMP.x, BOARDING_LAMP.y, BOARDING_LAMP.z) {
            self.clicked.push(event.player);
            return Decisions::new().cancel();
        }
        Decisions::new()
    }

    #[orewyn::on_world("orewyn:world/player-left")]
    fn left(&mut self, _ctx: &mut Ctx, event: &WorldEvent) {
        self.waiting.retain(|p| *p != event.player);
        if event.world.starts_with("example:match-") {
            for m in self.matches.iter_mut().filter(|m| m.name == event.world) {
                m.present = m.present.saturating_sub(1);
            }
        }
    }

    /// Lists players, pairs them, moves them, and unloads finished matches.
    #[orewyn::tick]
    fn run(&mut self, ctx: &mut Ctx) {
        for player in core::mem::take(&mut self.clicked) {
            if !self.waiting.contains(&player) {
                self.waiting.push(player);
                let _ = ctx.tell(
                    player,
                    &format!("On the arena list ({} of 2).", self.waiting.len()),
                );
            }
        }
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
