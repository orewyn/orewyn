use orewyn::prelude::*;

#[orewyn::plugin]
struct Counter {
    pings: u32,
}

#[orewyn::handlers]
impl Counter {
    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, _ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        self.pings += 1;
        Decisions::new()
    }

    // This world exports no hooks: the host would never call it, and the count would be lost.
    #[orewyn::save]
    fn save(&mut self, _ctx: &mut Ctx) -> Result<Vec<StateEntry>, Error> {
        Ok(vec![StateEntry::instance(self.pings.to_le_bytes().to_vec())])
    }
}

fn main() {}
