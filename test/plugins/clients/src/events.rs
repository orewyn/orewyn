//! Test plugins for the client events of milestone 0.0.12.

use orewyn::prelude::*;

/// Cancels moves past x = 50, and says where each applied move went.
#[orewyn::plugin(id = "test:moves")]
pub(crate) struct Moves {
    /// The height of the lowest move that the handler decided about.
    lowest: Option<f64>,
    /// What the handler found out when it decided about a turn.
    found: Option<String>,
}

#[orewyn::handlers(id = "test:moves")]
impl Moves {
    #[orewyn::on("orewyn:player/move")]
    fn check(&mut self, ctx: &mut Ctx, ev: &PlayerMove) -> Decisions<PlayerMove> {
        if ev.position.is_none() {
            self.found = Some(self::found(ctx, ev.player));
        }
        if let Some(Vec3 { y, .. }) = ev.position
            && self.lowest.is_none_or(|low| y < low)
        {
            self.lowest = Some(y);
        }
        match ev.position {
            Some(Vec3 { x, .. }) if x > 50.0 => Decisions::new().cancel(),
            _ => Decisions::new(),
        }
    }

    #[orewyn::react("orewyn:player/move")]
    fn moved(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerMove>) {
        if let Some(found) = self.found.take() {
            let _ = ctx.tell(r.event.player, &found);
        }
        if let Some(Vec3 { x, y, z }) = r.event.position {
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

/// How far a player gets who walks 5 blocks east from the spawn point, and
/// whether this one sneaks or uses an item. Both may be asked while deciding.
fn found(ctx: &mut Ctx, player: PlayerHandle) -> String {
    let walk = BoxMove::player([0.5, 63.0, 0.5], [5.0, -1.0, 0.0], true);
    let name = ctx.event_world().to_owned();
    let got = ctx.world(&name).and_then(|w| ctx.collide(w, &[walk]));
    let stance = ctx.stance(player).unwrap_or_default();
    let sneaking = stance.sneaking;
    let using = if stance.using_item { " using" } else { "" };
    match got.as_deref() {
        Ok([Vec3 { x, y, z }]) => format!("gets {x:.1} {y:.1} {z:.1} sneaking {sneaking}{using}"),
        Ok(other) => format!("gets {} answers", other.len()),
        Err(why) => format!("{why}{using}"),
    }
}

/// Sends each player who joins one payload, and says why a longer one and a
/// channel without a namespace are refused. Answers `connect <name>` as a
/// lobby plugin of Paper does: with a `Connect` on `bungeecord:main`, which it
/// sends only if the channel was registered.
#[orewyn::plugin(id = "test:payloads")]
#[derive(Default)]
pub(crate) struct Payloads;

#[orewyn::handlers(id = "test:payloads")]
impl Payloads {
    #[orewyn::command("connect <name:word>", needs_player)]
    fn connect(&mut self, ctx: &mut Ctx, cmd: &Command, name: &str) -> Result<(), Error> {
        let player = cmd.player()?;
        let channels = ctx.client_info(player)?.channels;
        if !channels.iter().any(|c| c == "bungeecord:main") {
            cmd.reply(ctx, "no proxy listens");
            return Ok(());
        }
        let mut data = Vec::new();
        for text in ["Connect", name] {
            let length = u16::try_from(text.len()).unwrap_or_default();
            data.extend_from_slice(&length.to_be_bytes());
            data.extend_from_slice(text.as_bytes());
        }
        ctx.send_payload(player, "bungeecord:main", &data)
    }

    #[orewyn::on_world("orewyn:world/player-entered")]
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
#[orewyn::plugin(id = "test:pings")]
#[derive(Default)]
pub(crate) struct Pings {
    last_move: u64,
}

#[orewyn::handlers(id = "test:pings")]
impl Pings {
    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if event.other_world.is_empty() {
            let _ = ctx.ping(event.player, 7);
        }
    }

    #[orewyn::react("orewyn:player/move")]
    fn moved(&mut self, _: &mut Ctx, r: &Reaction<PlayerMove>) {
        self.last_move = r.event.seq;
    }

    #[orewyn::react("orewyn:player/pong")]
    fn pong(&mut self, ctx: &mut Ctx, r: &Reaction<PlayerPong>) {
        let after = self.last_move > 0 && r.event.seq > self.last_move;
        let text = format!("pong {} after a move {after}", r.event.id);
        let _ = ctx.tell(r.event.player, &text);
    }
}
