//! Calls `example:greeting/greeter` for the MOTD, and has a fallback.
#![no_std]
#![forbid(unsafe_code)]

use orewyn::prelude::*;

// Checks that the manifest requires or lists the contract, and brings its calls in scope.
orewyn::contract!("example:greeting/greeter@1.0");

#[orewyn::plugin]
struct Consumer {
    line: String,
}

#[orewyn::handlers]
impl Consumer {
    /// A decide handler may call only read-only contracts, so the call is made
    /// by a system, which runs each tick, and the handler shows the last answer.
    #[orewyn::tick]
    fn refresh(&mut self, _ctx: &mut Ctx) {
        // The call can fail: the provider may be off. Fall back, do not trap.
        self.line = orewyn::contracts::call(greeter::greet("server list"))
            .unwrap_or_else(|_| String::from("Hello (no greeter)"));
    }

    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, _ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        Decisions::new().set_motd(Text::plain(self.line.clone()))
    }
}
