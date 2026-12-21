//! Test plugins for the client events of milestone 0.0.12.

use loam::prelude::*;

/// Cancels moves past x = 50, and says where each applied move went.
#[loam::plugin(id = "test:moves")]
pub(crate) struct Moves;

#[loam::handlers(id = "test:moves")]
impl Moves {
    #[loam::on("loam:player/move")]
    fn check(&mut self, _: &mut Ctx, ev: &PlayerMove) -> Decisions<PlayerMove> {
        match ev.position {
            Some([x, ..]) if x > 50.0 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }

    #[loam::react("loam:player/move")]
    fn moved(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMove>) {
        if let Some([x, y, z]) = r.event.position {
            let text = format!("moved {x} {y} {z} ground {}", r.event.on_ground);
            let _ = ctx.tell(r.event.player, &text);
        }
    }
}

/// Pings each player who joins, and says whether the pong came after the
/// moves that the client sent before it.
#[loam::plugin(id = "test:pings")]
#[derive(Default)]
pub(crate) struct Pings {
    last_move: u64,
}

#[loam::handlers(id = "test:pings")]
impl Pings {
    #[loam::on_world("loam:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if event.other_world.is_empty() {
            let _ = ctx.ping(event.player, 7);
        }
    }

    #[loam::react("loam:player/move")]
    fn moved(&mut self, _: &mut Ctx, r: &Reaction<PlayerMove>) {
        self.last_move = r.event.seq;
    }

    #[loam::react("loam:player/pong")]
    fn pong(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerPong>) {
        let after = self.last_move > 0 && r.event.seq > self.last_move;
        let text = format!("pong {} after a move {after}", r.event.id);
        let _ = ctx.tell(r.event.player, &text);
    }
}
