//! Test plugins for the client events of milestone 0.0.12.

use loam::prelude::*;

/// Cancels moves past x = 50, and says where each applied move went.
#[loam::plugin(id = "test:moves")]
pub(crate) struct Moves {
    /// The height of the lowest move that the handler decided about.
    lowest: Option<f64>,
}

#[loam::handlers(id = "test:moves")]
impl Moves {
    #[loam::on("loam:player/move")]
    fn check(&mut self, _: &mut Ctx, ev: &PlayerMove) -> Decisions<PlayerMove> {
        if let Some([_, y, _]) = ev.position
            && self.lowest.is_none_or(|low| y < low)
        {
            self.lowest = Some(y);
        }
        match ev.position {
            Some([x, ..]) if x > 50.0 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }

    #[loam::react("loam:player/move")]
    fn moved(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMove>) {
        if let Some([x, y, z]) = r.event.position {
            let text = format!("moved {x} {y} {z} ground {}", r.event.on_ground);
            if self.lowest.is_some_and(|low| low < 63.0) && y >= 63.0 {
                // A move that validation refused: only decide saw it.
                self.lowest = None;
                let _ = ctx.tell(r.event.player, "saw a move into the floor");
            }
            let _ = ctx.tell(r.event.player, &text);
        }
    }
}

/// Sends each player who joins one payload, and says why a longer one and a
/// channel without a namespace are refused.
#[loam::plugin(id = "test:payloads")]
#[derive(Default)]
pub(crate) struct Payloads;

#[loam::handlers(id = "test:payloads")]
impl Payloads {
    #[loam::on_world("loam:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !event.other_world.is_empty() {
            return;
        }
        let player = event.player;
        let _ = ctx.send_payload(player, "acme:hello", b"hi");
        for (channel, length) in [("acme:big", 32_768), ("hello", 1)] {
            if let Err(why) = ctx.send_payload(player, channel, &vec![0; length]) {
                let _ = ctx.tell(player, &why.to_string());
            }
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
