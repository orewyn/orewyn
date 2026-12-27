//! The test plugins of `host:instance`: the server list says what the plugin
//! reads about the instance, and one plugin makes every tick slow.
#![no_std]

extern crate alloc;

use alloc::format;
use alloc::string::String;

use orewyn::prelude::*;

#[orewyn::plugin(id = "test:instance")]
struct Instance {
    /// The `greeting` setting, as `start` read it.
    greeting: String,
}

#[orewyn::handlers(id = "test:instance")]
impl Instance {
    /// For the reload test: keeps the greeting that the folder holds at the start.
    #[orewyn::start]
    fn start(&mut self, ctx: &mut Ctx) -> Result<(), Error> {
        if let Some(greeting) = ctx.setting("greeting") {
            self.greeting = format!("born with {greeting};");
        }
        Ok(())
    }

    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        let offline = ctx.offline_mode();
        let ours = ctx.orewyn_version();
        let game = ctx.minecraft_version();
        let max = ctx.max_players();
        let micros = ctx.tick_time().as_micros();
        let rate = ctx.tick_rate();
        let plugins = ctx.running_plugins().join(",");
        let versions: alloc::vec::Vec<_> = ctx
            .running_plugin_versions()
            .iter()
            .map(|(id, version)| alloc::format!("{id} {version}"))
            .collect();
        let versions = versions.join(",");
        let name = ctx.instance_name();
        let greeting = &self.greeting;
        Decisions::new().set_motd(text!(
            "offline mode: {offline};{ours};{game};{max};{micros};{rate:.1};{plugins};{versions};{name};{greeting}"
        ))
    }
}

/// Spins for some hundred microseconds in every tick.
#[orewyn::plugin(id = "test:instance/slow")]
struct Slow;

#[orewyn::handlers(id = "test:instance/slow")]
impl Slow {
    #[orewyn::start]
    fn start(&mut self, ctx: &mut Ctx) -> Result<(), Error> {
        ctx.every("spin", 1)
    }

    #[orewyn::timer]
    fn spin(&mut self, _ctx: &mut Ctx, _name: &str) {
        let mut x = 0_u64;
        for i in 0..2_000_000 {
            x = core::hint::black_box(x.wrapping_add(i));
        }
    }
}

orewyn::export!(Instance, Slow);
