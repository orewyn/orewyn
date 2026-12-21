use loam::prelude::*;

#[loam::plugin]
struct Fail;

#[loam::handlers]
impl Fail {
    #[loam::on("loam:player/login")]
    fn login(&mut self, _ctx: &mut Ctx, _ev: &PlayerLogin) -> Decisions<PlayerLogin> {
        Decisions::new().cancel()
    }
}

fn main() {}
