//! The test plugin of cookies and transfers.

use orewyn::prelude::*;

use crate::joined;

/// Gives a player who joins a cookie and sends them on. A login that brings
/// the cookie back is refused with what the cookie says, which shows that the
/// plugin read it.
#[orewyn::plugin(id = "test:traveller")]
pub struct Traveller;

#[orewyn::handlers(id = "test:traveller")]
impl Traveller {
    #[orewyn::on("orewyn:player/login")]
    fn login(&mut self, _: &mut Ctx, ev: &PlayerLogin) -> Decisions<PlayerLogin> {
        match ev.cookie("test:ticket") {
            Some(ticket) => {
                let ticket = String::from_utf8_lossy(ticket);
                Decisions::new()
                    .cancel()
                    .set_reason(format!("ticket {ticket}"))
            }
            None => Decisions::new(),
        }
    }

    #[orewyn::on_world("orewyn:world/player-entered")]
    fn entered(&mut self, ctx: &mut Ctx, event: &WorldEvent) {
        if !joined(event) {
            return;
        }
        let p = event.player;
        let long = [0; 5121];
        if let Err(e) = ctx.store_cookie(p, "test:long", &long) {
            let _ = ctx.tell(p, &format!("refused: {e}"));
        }
        if ctx
            .store_cookie(p, "test:ticket", b"7 to the arena")
            .is_ok()
        {
            let _ = ctx.transfer(p, "arena.example", 25_570);
        }
    }
}
