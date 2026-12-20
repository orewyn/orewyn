//! One component with many behaviours, chosen by the plugin ID that the host
//! passes to `init`. The tests of the plugin host attach a manifest to it
//! for each behaviour they need.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use loam_guest::columns::{Cache, Column, handles, padded_str};
use loam_guest::logging_extension::exports::loam::plugin::entry::{
    Guest, Requirements, ScopeContext, TickInput, TickOutput,
};
use loam_guest::logging_extension::host::log::log as host_log;
use loam_guest::logging_extension::loam::plugin::types::{Command, LogLine, WriteColumn};
use loam_guest::logging_extension::loam::status::ping::{PingDecision, SampleEntry, Span};
use loam_guest::png::gradient_64;
use loam_guest::state::Single;

static STATE: Single<State> = Single::new();

struct State {
    id: String,
    frame: u32,
    cache: Cache,
}

struct Behaviors;

fn text(s: &str) -> Vec<Span> {
    vec![Span {
        text: s.to_string(),
        color: None,
        style: 0,
    }]
}

fn nothing() -> PingDecision {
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

fn motd(s: &str) -> PingDecision {
    PingDecision {
        motd: Some(text(s)),
        ..nothing()
    }
}

impl Guest for Behaviors {
    fn init(id: String) -> Result<Requirements, String> {
        let reads = match id.as_str() {
            "test:shared/b" | "test:shared/b-undeclared" => vec!["test:greeting".to_string()],
            "test:sample" | "test:shared/a" => vec!["host:player/profile".to_string()],
            _ => Vec::new(),
        };
        STATE.with(
            || State {
                id: String::new(),
                frame: 0,
                cache: Cache::default(),
            },
            |s| s.id = id,
        );
        Ok(Requirements {
            reads,
            contracts: Vec::new(),
        })
    }

    fn start(_context: ScopeContext) -> Result<(), String> {
        Ok(())
    }

    fn tick(input: TickInput) -> Result<TickOutput, String> {
        STATE.with(
            || State {
                id: String::new(),
                frame: 0,
                cache: Cache::default(),
            },
            |s| s.run(&input),
        )
    }
}

impl State {
    fn run(&mut self, input: &TickInput) -> Result<TickOutput, String> {
        let mut out = TickOutput {
            writes: Vec::new(),
            commands: Vec::new(),
            decisions: Vec::new(),
        };
        let id = self.id.clone();
        match id.as_str() {
            "test:frames" => {
                for _ in &input.pings {
                    let n = self.frame % 3;
                    self.frame += 1;
                    out.decisions.push(motd(&format!("frame {n}")));
                }
            }
            "test:hang" if !input.pings.is_empty() => loop {
                core::hint::spin_loop();
            },
            "test:slow" => {
                spin(4_000_000);
                out.decisions = input.pings.iter().map(|_| motd("slow but done")).collect();
            }
            "test:memory" if !input.pings.is_empty() => {
                let mut hog: Vec<Vec<u8>> = Vec::new();
                loop {
                    hog.push(vec![1u8; 8 << 20]);
                    core::hint::black_box(&hog);
                }
            }
            "test:flaky" => {
                for p in &input.pings {
                    if p.client_protocol == 5 {
                        core::arch::wasm32::unreachable();
                    }
                    out.decisions.push(motd("flaky is fine"));
                }
            }
            "test:logger" => {
                if !input.pings.is_empty() {
                    let _ = host_log::write(2, "hello from the logger plugin");
                }
                out.decisions = input.pings.iter().map(|_| motd("logged")).collect();
            }
            "test:sample" => self.sample(input, &mut out),
            "test:shared/a" => self.greet(input, &mut out),
            "test:shared/b" | "test:shared/b-undeclared" => self.shared_b(input, &mut out),
            other => {
                if let Some(field) = other.strip_prefix("test:fields/") {
                    out.decisions = input.pings.iter().map(|_| field_decision(field)).collect();
                }
            }
        }
        out.commands.push(Command::Log(LogLine {
            level: 0,
            message: format!("{id} ran at tick {}", input.tick),
        }));
        Ok(out)
    }

    /// Lists every player's name in the sample.
    fn sample(&mut self, input: &TickInput, out: &mut TickOutput) {
        let names = self.profile_names(input);
        let entries: Vec<SampleEntry> = names
            .into_iter()
            .map(|name| SampleEntry {
                name,
                uuid: "00000000-0000-0000-0000-000000000000".to_string(),
            })
            .collect();
        out.decisions = input
            .pings
            .iter()
            .map(|_| PingDecision {
                sample: Some(entries.clone()),
                ..nothing()
            })
            .collect();
    }

    fn profile_names(&mut self, input: &TickInput) -> Vec<String> {
        let Some(q) = input.queries.first() else {
            return Vec::new();
        };
        let col = &q.columns[0];
        let data = self
            .cache
            .column(q.query.as_bytes(), col.data.clone(), col.unchanged)
            .to_vec();
        Column::new(&data, 32)
            .rows()
            .map(|row| padded_str(&row[16..]).to_string())
            .collect()
    }

    /// Writes `test:greeting` for each player: "hi " and the name, in 16 bytes.
    fn greet(&mut self, input: &TickInput, out: &mut TickOutput) {
        let names = self.profile_names(input);
        let mut data = Vec::new();
        for name in &names {
            let mut row = [0u8; 16];
            let line = format!("hi {name}");
            let n = line.len().min(16);
            row[..n].copy_from_slice(&line.as_bytes()[..n]);
            data.extend_from_slice(&row);
        }
        out.writes.push(WriteColumn {
            query: "players".to_string(),
            component: "test:greeting".to_string(),
            data,
        });
    }

    /// Puts the greetings that plugin A wrote into the MOTD.
    fn shared_b(&mut self, input: &TickInput, out: &mut TickOutput) {
        let Some(q) = input.queries.first() else {
            return;
        };
        let col = &q.columns[0];
        let data = self
            .cache
            .column(q.query.as_bytes(), col.data.clone(), col.unchanged)
            .to_vec();
        let greetings: Vec<String> = Column::new(&data, 16)
            .rows()
            .map(|r| padded_str(r).to_string())
            .collect();
        let line = if greetings.is_empty() {
            "nobody".to_string()
        } else {
            greetings.join(" / ")
        };
        let _ = handles(&[]);
        out.decisions = input.pings.iter().map(|_| motd(&line)).collect();
    }
}

fn field_decision(field: &str) -> PingDecision {
    match field {
        "motd" => PingDecision {
            motd: Some(vec![
                Span {
                    text: "Hello ".to_string(),
                    color: Some("gold".to_string()),
                    style: 1,
                },
                Span {
                    text: "from a plugin".to_string(),
                    color: None,
                    style: 2,
                },
            ]),
            ..nothing()
        },
        "version" => PingDecision {
            version_name: Some("Custom version text".to_string()),
            protocol: Some(999_999),
            ..nothing()
        },
        "online" => PingDecision {
            online: Some(7),
            ..nothing()
        },
        "max" => PingDecision {
            max: Some(42),
            ..nothing()
        },
        "sample" => PingDecision {
            sample: Some(vec![
                SampleEntry {
                    name: "Line one".to_string(),
                    uuid: "00000000-0000-0000-0000-000000000001".to_string(),
                },
                SampleEntry {
                    name: "Line two".to_string(),
                    uuid: "00000000-0000-0000-0000-000000000002".to_string(),
                },
            ]),
            ..nothing()
        },
        "favicon" => PingDecision {
            favicon: Some(gradient_64(10)),
            ..nothing()
        },
        _ => nothing(),
    }
}

/// Burns time without a clock: the work is counted, not timed.
fn spin(n: u32) {
    let mut x = 0u32;
    for i in 0..n {
        x = core::hint::black_box(x.wrapping_add(i));
    }
    core::hint::black_box(x);
}

loam_guest::logging_extension::export!(Behaviors with_types_in loam_guest::logging_extension);
