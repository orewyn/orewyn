//! Calls both engine contracts for the first player and shows the answers
//! in the version text of the server list.
#![no_std]
#![forbid(unsafe_code)]

use loam::prelude::*;

// Both interfaces are called `api`, so the second one gets a name of its own.
loam::contract!("test:engine-motion/api@1.0" as motion);
loam::contract!("test:engine-collision/api@1.0" as collision);

#[loam::plugin]
struct Caller {
    line: String,
}

#[loam::handlers]
impl Caller {
    /// A system makes the calls: a decide handler may call only read-only contracts.
    #[loam::tick]
    fn refresh(&mut self, ctx: &mut Ctx) {
        let Some(player) = ctx.query("players").and_then(|q| q.players().next()) else {
            return;
        };
        let speed = loam::contracts::call(motion::speed_of(player.to_wit()));
        let boosted = loam::contracts::call(motion::boost(player.to_wit(), 3));
        let stand = loam::contracts::call(collision::can_stand(player.to_wit(), 0, 64, 0));
        // A call can fail while the engine is off or busy: keep the last answer.
        if let (Ok(speed), Ok(boosted), Ok(stand)) = (speed, boosted, stand) {
            let stand = if stand { "yes" } else { "no" };
            self.line = format!("speed {speed}, boosted {boosted}, stand {stand}");
        }
    }

    #[loam::on("loam:status/ping")]
    fn ping(&mut self, _ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        if self.line.is_empty() {
            return Decisions::new();
        }
        Decisions::new().set_version_name(self.line.clone())
    }
}
