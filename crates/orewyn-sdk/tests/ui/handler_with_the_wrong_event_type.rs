use orewyn::prelude::*;

#[orewyn::plugin]
struct Fail;

#[orewyn::handlers]
impl Fail {
    // The manifest subscribes to pings, but the handler takes a login.
    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, _ctx: &mut Ctx, _ev: &PlayerLogin) -> Decisions<PlayerLogin> {
        Decisions::new()
    }
}

fn main() {}
