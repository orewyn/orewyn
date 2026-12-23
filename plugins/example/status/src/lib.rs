//! The example status plugin, written on the SDK: a rotating MOTD and icon,
//! a hover list built from the player components, and a version text. One
//! package, three plugins: `example:status` (version text),
//! `example:status/frames` and `example:status/sample`.
#![no_std]

use orewyn::components::padded_str;
use orewyn::prelude::*;
use orewyn_guest::png::gradient_64;

/// Sets the version text.
#[orewyn::plugin(id = "example:status")]
struct Version;

#[orewyn::handlers(id = "example:status")]
impl Version {
    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, _ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        Decisions::new().set_version_name("orewyn 0.0.2 example")
    }
}

/// A different MOTD and icon for each ping.
#[orewyn::plugin(id = "example:status/frames")]
struct Frames {
    frame: u32,
}

#[orewyn::handlers(id = "example:status/frames")]
impl Frames {
    /// One frame for each ping: obfuscated text is animated by the client.
    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, _ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        let n = self.frame;
        self.frame = self.frame.wrapping_add(1);
        let line = match n % 4 {
            0 => text!("orewyn")
                .color("gold")
                .bold()
                .then(text!(" plugin host").color("yellow")),
            1 => text!("orewyn")
                .color("aqua")
                .bold()
                .then(text!(" runs WebAssembly").color("white")),
            2 => text!("orewyn")
                .color("green")
                .bold()
                .then(text!(" ||||| ").color("dark_green").styled(16))
                .then(text!("0.0.2").color("white").italic()),
            _ => text!("orewyn")
                .color("light_purple")
                .bold()
                .then(text!(" says hello").color("white").italic()),
        };
        let second = text!("\nPing number {n}").color("gray");
        let icon = gradient_64(u8::try_from(n.wrapping_mul(40) % 256).unwrap_or(0));
        Decisions::new()
            .set_motd(line.then(second))
            .set_favicon(icon)
    }
}

/// A hover list of the players that are online.
#[orewyn::plugin(id = "example:status/sample")]
struct Sample;

#[orewyn::handlers(id = "example:status/sample")]
impl Sample {
    #[orewyn::on("orewyn:status/ping")]
    fn ping(&mut self, ctx: &mut Ctx, _ev: &StatusPing) -> Decisions<StatusPing> {
        let mut lines = Decisions::new().add_sample(SampleEntry::line("orewyn 0.0.2 example"));
        let names: Vec<String> = ctx.query("players").map_or_else(Vec::new, |q| {
            q.column::<[u8; 32]>("host:player/profile")
                .iter()
                .map(|r| padded_str(&r[16..]).to_string())
                .collect()
        });
        if names.is_empty() {
            lines = lines.add_sample(SampleEntry::line("Nobody is playing"));
        }
        for name in names {
            lines = lines.add_sample(SampleEntry::line(format!("- {name}")));
        }
        lines
    }
}

orewyn::export!(Version, Frames, Sample);
