//! Ticks a herd of mobs once for each status ping, for the benchmark `ai`. The host the client
//! typed picks the herd, as `goals:10000` or `brains:10000`.
#![no_std]

extern crate alloc;

mod herd;

use alloc::format;

use herd::Herd;
use orewyn::prelude::*;

/// The herd of the last host that was asked for.
#[orewyn::plugin(id = "test:ai")]
#[derive(Default)]
struct Ai {
    herd: Option<(String, Herd)>,
    tick: u32,
}

#[orewyn::handlers(id = "test:ai")]
impl Ai {
    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, _ctx: &mut Ctx, ev: &StatusPing) -> Decisions<StatusPing> {
        if self.herd.as_ref().is_none_or(|(host, _)| *host != ev.host) {
            let (kind, mobs) = ev.host.split_once(':').unwrap_or(("goals", "0"));
            let mobs = mobs.parse().unwrap_or(0);
            let herd = if kind == "brains" {
                Herd::brains(mobs)
            } else {
                Herd::goals(mobs)
            };
            self.herd = Some((ev.host.clone(), herd));
        }
        self.tick += 1;
        let done = self
            .herd
            .as_mut()
            .map_or(0, |(_, herd)| herd.tick(self.tick));
        #[cfg(target_arch = "wasm32")]
        let pages = core::arch::wasm32::memory_size(0);
        #[cfg(not(target_arch = "wasm32"))]
        let pages = 0;
        Decisions::new().set_version_name(format!("{done} {pages}"))
    }
}
