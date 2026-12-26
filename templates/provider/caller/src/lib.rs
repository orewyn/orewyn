//! Calls both engine contracts for the first player and shows the answers
//! in the version text of the server list.
#![no_std]
#![forbid(unsafe_code)]

use orewyn::prelude::*;

// Both interfaces are called `api`, so the second one gets a name of its own.
orewyn::contract!("test:engine-motion/api@1.0" as motion);
orewyn::contract!("test:engine-collision/api@1.0" as collision);

#[orewyn::plugin]
struct Caller {
    line: String,
}

#[orewyn::handlers]
impl Caller {
    /// A system makes the calls: a decide handler may call only read-only contracts.
    #[orewyn::tick]
    fn refresh(&mut self, ctx: &mut Ctx) {
        let Some(player) = ctx.query("players").and_then(|q| q.players().next()) else {
            return;
        };
        let speed = orewyn::contracts::call(motion::speed_of(player.to_wit()));
        let boosted = orewyn::contracts::call(motion::boost(player.to_wit(), 3));
        let stand = orewyn::contracts::call(collision::can_stand(player.to_wit(), 0, 64, 0));
        // A call can fail while the engine is off or busy: keep the last answer.
        if let (Ok(speed), Ok(boosted), Ok(stand)) = (speed, boosted, stand) {
            let stand = if stand { "yes" } else { "no" };
            self.line = format!("speed {speed}, boosted {boosted}, stand {stand}");
        }
    }

    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, _ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        if self.line.is_empty() {
            return Decisions::new();
        }
        Decisions::new().set_version_name(self.line.clone())
    }
}
