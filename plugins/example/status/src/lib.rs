//! The example status plugin: a rotating MOTD and icon, a hover list built
//! from the player components, and a version text. One package, three
//! plugins: `example:status` (version text), `example:status/frames` and
//! `example:status/sample`.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use loam_guest::columns::{Column, padded_str};
use loam_guest::extension::exports::loam::plugin::entry::{
    Guest, Requirements, ScopeContext, TickInput, TickOutput,
};
use loam_guest::extension::loam::status::ping::{PingDecision, SampleEntry, Span};
use loam_guest::png::gradient_64;
use loam_guest::state::Single;

static STATE: Single<State> = Single::new();

#[derive(Default)]
struct State {
    id: String,
    frame: u32,
}

struct Example;

fn span(text: &str, color: &str, style: u8) -> Span {
    Span {
        text: text.to_string(),
        color: Some(color.to_string()),
        style,
    }
}

fn none() -> PingDecision {
    PingDecision {
        motd: None,
        version_name: None,
        protocol: None,
        online: None,
        max: None,
        sample: None,
        favicon: None,
    }
}

impl Guest for Example {
    fn init(id: String) -> Result<Requirements, String> {
        let reads = if id == "example:status/sample" {
            vec!["host:player/profile".to_string()]
        } else {
            Vec::new()
        };
        STATE.with(State::default, |s| s.id = id);
        Ok(Requirements {
            reads,
            contracts: Vec::new(),
        })
    }

    fn start(_context: ScopeContext) -> Result<(), String> {
        Ok(())
    }

    fn tick(input: TickInput) -> Result<TickOutput, String> {
        STATE.with(State::default, |s| Ok(s.run(&input)))
    }
}

impl State {
    fn run(&mut self, input: &TickInput) -> TickOutput {
        let mut decisions = Vec::new();
        let names = Self::names(input);
        for _ in &input.pings {
            decisions.push(match self.id.as_str() {
                "example:status" => PingDecision {
                    version_name: Some("Loam 0.0.2 example".to_string()),
                    ..none()
                },
                "example:status/frames" => self.frame(),
                _ => Self::sample(&names),
            });
        }
        TickOutput {
            writes: Vec::new(),
            commands: Vec::new(),
            decisions,
        }
    }

    /// One frame for each ping: a different MOTD and icon, and obfuscated
    /// text, which the client animates on its own.
    fn frame(&mut self) -> PingDecision {
        let n = self.frame;
        self.frame = self.frame.wrapping_add(1);
        let line = match n % 4 {
            0 => vec![span("Loam", "gold", 1), span(" plugin host", "yellow", 0)],
            1 => vec![span("Loam", "aqua", 1), span(" runs WebAssembly", "white", 0)],
            2 => vec![
                span("Loam", "green", 1),
                span(" ||||| ", "dark_green", 16),
                span("0.0.2", "white", 2),
            ],
            _ => vec![span("Loam", "light_purple", 1), span(" says hello", "white", 2)],
        };
        let second = span(&format!("\nPing number {n}"), "gray", 0);
        let mut motd = line;
        motd.push(second);
        PingDecision {
            motd: Some(motd),
            favicon: Some(gradient_64(u8::try_from(n.wrapping_mul(40) % 256).unwrap_or(0))),
            ..none()
        }
    }

    fn names(input: &TickInput) -> Vec<String> {
        let Some(q) = input.queries.first() else {
            return Vec::new();
        };
        let Some(col) = q.columns.first() else {
            return Vec::new();
        };
        Column::new(&col.data, 32)
            .rows()
            .map(|r| padded_str(&r[16..]).to_string())
            .collect()
    }

    fn sample(names: &[String]) -> PingDecision {
        let mut lines = vec![entry("Loam 0.0.2 example")];
        if names.is_empty() {
            lines.push(entry("Nobody is playing"));
        }
        lines.extend(names.iter().map(|n| entry(&format!("- {n}"))));
        PingDecision {
            sample: Some(lines),
            ..none()
        }
    }
}

fn entry(text: &str) -> SampleEntry {
    SampleEntry {
        name: text.to_string(),
        uuid: "00000000-0000-0000-0000-000000000000".to_string(),
    }
}

loam_guest::extension::export!(Example with_types_in loam_guest::extension);
