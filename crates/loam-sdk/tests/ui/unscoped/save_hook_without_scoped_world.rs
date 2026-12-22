use loam::prelude::*;

#[loam::plugin]
struct Counter {
    pings: u32,
}

#[loam::handlers]
impl Counter {
    #[loam::on("loam:status/ping")]
    fn ping(&mut self, _ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        self.pings += 1;
        Decisions::new()
    }

    // This world exports no hooks: the host would never call it, and the count would be lost.
    #[loam::save]
    fn save(&mut self, _ctx: &mut Ctx) -> Result<Vec<StateEntry>, Error> {
        Ok(vec![StateEntry::instance(self.pings.to_le_bytes().to_vec())])
    }
}

fn main() {}
