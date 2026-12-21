//! Counts the pings of the server list and keeps the count across a hot reload or a trap.
#![no_std]
#![forbid(unsafe_code)]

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
        Decisions::new().set_motd(text!("Ping {}", self.pings))
    }

    /// Called before a reload, and at intervals so that a trap can restore the last good state.
    #[loam::save]
    fn save(&mut self, _ctx: &mut Ctx) -> Result<Vec<StateEntry>, Error> {
        Ok(vec![StateEntry::instance(self.pings.to_le_bytes().to_vec())])
    }

    /// Called on the new copy with what `save` returned.
    #[loam::restore]
    fn restore(&mut self, _ctx: &mut Ctx, _from: &str, entries: Vec<StateEntry>) -> Result<(), Error> {
        for entry in entries {
            if let Ok(bytes) = <[u8; 4]>::try_from(entry.bytes.as_slice()) {
                self.pings = u32::from_le_bytes(bytes);
            }
        }
        Ok(())
    }
}
