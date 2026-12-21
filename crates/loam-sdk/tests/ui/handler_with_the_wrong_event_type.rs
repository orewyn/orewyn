use loam::prelude::*;

#[loam::plugin]
struct Fail;

#[loam::handlers]
impl Fail {
    // The manifest subscribes to pings, but the handler takes a login.
    #[loam::on("loam:status/ping")]
    fn ping(&mut self, _ctx: &mut Ctx, _ev: &PlayerLogin) -> Decisions<PlayerLogin> {
        Decisions::new()
    }
}

fn main() {}
