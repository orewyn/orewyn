use orewyn::prelude::*;

#[orewyn::plugin]
struct Fail;

#[orewyn::handlers]
impl Fail {
    #[orewyn::on("orewyn:player/login")]
    fn login(&mut self, _ctx: &mut Ctx, _ev: &PlayerLogin) -> Decisions<PlayerLogin> {
        Decisions::new().cancel()
    }
}

fn main() {}
