//! One component with many behaviours, chosen by the plugin ID that the host
//! passes to `init`. The tests of the plugin host attach a manifest to it
//! for each behaviour they need.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use orewyn_shared::guest::columns::{Cache, Column, handles, padded_str};
use orewyn_shared::guest::logging_extension::exports::orewyn::plugin::entry::{
    Guest, Requirements, ScopeContext, TickInput, TickOutput,
};
use orewyn_shared::guest::logging_extension::host::log::log as host_log;
use orewyn_shared::guest::logging_extension::orewyn::plugin::types::{
    Command, LogLine, WriteColumn,
};
use orewyn_shared::guest::logging_extension::orewyn::status::ping::{SampleEntry, Span};
use orewyn_shared::guest::png::gradient_64;
use orewyn_shared::guest::state::Single;

orewyn_shared::ping_decisions!(logging_extension);

mod events;

static STATE: Single<State> = Single::new();

struct State {
    id: String,
    frame: u32,
    cache: Cache,
    events: events::Seen,
}

struct Behaviors;

fn text(s: &str) -> Vec<Span> {
    vec![Span {
        text: s.to_string(),
        color: None,
        style: 0,
        extra: None,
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
            "test:sample" | "test:shared/a" | "test:defines" => {
                vec!["host:player/profile".to_string()]
            }
            other
                if bench_kind(other)
                    .is_some_and(|k| matches!(k, "rows" | "quadratic" | "empty")) =>
            {
                vec!["host:player/profile".to_string()]
            }
            _ => Vec::new(),
        };
        STATE.with(
            || State {
                id: String::new(),
                frame: 0,
                cache: Cache::default(),
                events: events::Seen::default(),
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
                events: events::Seen::default(),
            },
            |s| s.run(&input),
        )
    }
}

/// The bits of NaN values that the processor makes from `n`, which the compiler cannot
/// work out before.
fn nans(n: f64) -> String {
    let n = core::hint::black_box(n);
    let infinite = n / 0.0;
    let made = [
        infinite - infinite,
        infinite * 0.0,
        (n - n) / (n - n),
        -(infinite - infinite),
    ];
    let bits: Vec<String> = made
        .iter()
        .map(|v| format!("{} {:016x}", v.is_nan(), v.to_bits()))
        .collect();
    bits.join(", ")
}

/// Bytes of output for each pair of rows, so that the pairs outweigh the cost of each row (the
/// join of a player) even in a run with few ticks: the fitted exponent stays well over the 1.7
/// at which the gate calls a curve quadratic.
const PAIR_BYTES: usize = 16384;

impl State {
    fn run(&mut self, input: &TickInput) -> Result<TickOutput, String> {
        let mut out = TickOutput {
            writes: Vec::new(),
            commands: Vec::new(),
            decided: Vec::new(),
            verdict: None,
        };
        let id = self.id.clone();
        match id.as_str() {
            "test:frames" => {
                out.decided = ping_batch(input, |_| {
                    let n = self.frame % 3;
                    self.frame += 1;
                    motd(&format!("frame {n}"))
                });
            }
            "test:nan" => {
                out.decided = ping_batch(input, |_| {
                    self.frame += 1;
                    motd(&nans(f64::from(self.frame)))
                });
            }
            "test:hang" if !ping_requests(input).is_empty() => loop {
                core::hint::spin_loop();
            },
            // Lasts many milliseconds: the host counts deadlines in ticks of a clock thread,
            // which a busy machine can leave unscheduled for a few of them.
            "test:slow" => {
                spin(40_000_000);
                out.decided = ping_batch(input, |_| motd("slow but done"));
            }
            "test:memory" if !ping_requests(input).is_empty() => {
                let mut hog: Vec<Vec<u8>> = Vec::new();
                loop {
                    hog.push(vec![1u8; 8 << 20]);
                    core::hint::black_box(&hog);
                }
            }
            "test:flaky" => {
                out.decided = ping_batch(input, |p| {
                    if p.client_protocol == 5 {
                        core::arch::wasm32::unreachable();
                    }
                    motd("flaky is fine")
                });
            }
            "test:logger" => {
                if !ping_requests(input).is_empty() {
                    let _ = host_log::write(2, "hello from the logger plugin");
                }
                out.decided = ping_batch(input, |_| motd("logged"));
            }
            "test:sample" => self.sample(input, &mut out),
            "test:defines" => self.events.run(input, &mut out),
            "test:shared/a" => self.greet(input, &mut out),
            "test:shared/b" | "test:shared/b-undeclared" => self.shared_b(input, &mut out),
            other => {
                if let Some(kind) = bench_kind(other) {
                    self.bench(kind, input, &mut out);
                } else if let Some(field) = other.strip_prefix("test:fields/") {
                    out.decided = ping_batch(input, |_| field_decision(field));
                }
            }
        }
        out.commands.push(Command::Log(LogLine {
            level: 0,
            message: format!("{id} ran at tick {}", input.tick),
        }));
        Ok(out)
    }

    /// The behaviours of the benchmark scenarios (`bench/scenarios/`).
    fn bench(&mut self, kind: &str, input: &TickInput, out: &mut TickOutput) {
        use orewyn_shared::guest::logging_extension::orewyn::plugin::types::{
            BatchDecisions, Body, Decision, ItemDecisions, Modifier, Op,
        };
        match kind {
            // One Modify of the online count for each status request.
            "modify" => {
                let items: Vec<ItemDecisions> = ping_requests(input)
                    .iter()
                    .map(|_| ItemDecisions {
                        decisions: vec![Decision {
                            field: "online".to_string(),
                            op: Op::Modify(Modifier::Plus(1.0)),
                        }],
                    })
                    .collect();
                if !items.is_empty() {
                    out.decided = vec![BatchDecisions {
                        event: "orewyn:status/ping".to_string(),
                        items,
                    }];
                }
            }
            // An answer, with no decision, for each login.
            "login" => {
                let items: Vec<ItemDecisions> = input
                    .decide
                    .iter()
                    .filter(|b| b.event == "orewyn:player/login")
                    .flat_map(|b| &b.items)
                    .filter(|i| matches!(i.body, Body::Login(_)))
                    .map(|_| ItemDecisions {
                        decisions: Vec::new(),
                    })
                    .collect();
                if !items.is_empty() {
                    out.decided = vec![BatchDecisions {
                        event: "orewyn:player/login".to_string(),
                        items,
                    }];
                }
            }
            // Reads every row of the query.
            "rows" => {
                core::hint::black_box(self.profile_names(input).len());
            }
            // Work for each pair of rows: the cost grows with the square of the rows. The
            // work is one log line that the host copies, so that the gate sees it in the
            // bytes allocated, which do not depend on the speed of the machine.
            "quadratic" => {
                let rows = self.profile_names(input).len();
                out.commands.push(Command::Log(LogLine {
                    level: 0,
                    message: "x".repeat(rows * rows * PAIR_BYTES),
                }));
            }
            _ => {}
        }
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
        out.decided = ping_batch(input, |_| PingDecision {
            sample: Some(entries.clone()),
            ..nothing()
        });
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
        out.decided = ping_batch(input, |_| motd(&line));
    }
}

/// The benchmark behaviour of a plugin ID such as `test:bench/modify-3`.
fn bench_kind(id: &str) -> Option<&str> {
    id.strip_prefix("test:bench/")?.split('-').next()
}

fn field_decision(field: &str) -> PingDecision {
    match field {
        "motd" => PingDecision {
            motd: Some(vec![
                Span {
                    text: "Hello ".to_string(),
                    color: Some("gold".to_string()),
                    style: 1,
                    extra: None,
                },
                Span {
                    text: "from a plugin".to_string(),
                    color: None,
                    style: 2,
                    extra: None,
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

orewyn_shared::guest::logging_extension::export!(Behaviors with_types_in orewyn_shared::guest::logging_extension);
