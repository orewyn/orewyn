//! Records telemetry of every kind, for the tests of `host:telemetry`: `round <mode>` from the
//! console, each status ping while it decides, and a job.
#![no_std]

extern crate alloc;

use alloc::vec::Vec;

use orewyn::prelude::*;

#[orewyn::plugin]
#[derive(Default)]
struct Telemetry;

#[orewyn::handlers]
impl Telemetry {
    #[orewyn::command("round <mode:word>")]
    fn round(&mut self, ctx: &mut Ctx, _cmd: &Command, mode: &str) -> Result<(), Error> {
        let (logger, meter, tracer) = (ctx.logger(), ctx.meter(), ctx.tracer());
        let mut round = tracer.span(
            "round.start",
            &[("minecraft.world.id", "orewyn:world".into())],
        );
        round.set("mode", mode);
        logger.info(
            "a round starts",
            &[("mode", mode.into()), ("size", 3.into())],
        );
        meter
            .counter("rounds", "{round}")
            .add(1.0, &[("mode", mode.into())]);
        meter.gauge("waiting", "{player}").set(4.0, &[]);
        meter.histogram("round.duration", "s").record(0.2, &[]);
        let mut map = tracer.span("map.load", &[]);
        map.fail("no_map");
        map.end();
        // The host ends what a plugin forgets.
        core::mem::forget(tracer.span("forgotten", &[]));
        // What breaks a rule is left out, and the plugin goes on.
        meter.counter("Bad Name", "").add(1.0, &[]);
        ctx.start_job(b"")?;
        Ok(())
    }

    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        ctx.meter().counter("pings", "{ping}").add(1.0, &[]);
        Decisions::new()
    }

    #[orewyn::job]
    fn work(&mut self, ctx: &mut Ctx, _input: &[u8]) -> Result<Vec<u8>, Error> {
        let _span = ctx.tracer().span("work", &[]);
        ctx.meter().counter("jobs", "{job}").add(1.0, &[]);
        ctx.logger().info("a job works", &[]);
        Ok(Vec::new())
    }
}
