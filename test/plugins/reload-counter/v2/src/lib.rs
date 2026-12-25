//! Version 2 of the reload test plugin: the same count, shown as
//! "v2 frame N". Its `restore` reads the version-1 state. The plugin IDs
//! ending in `/restore-error`, `/restore-trap`, `/restore-hang` and
//! `/restore-slow` make `restore` return an error, trap, never return and
//! spend time, so the tests can check the rollback.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use orewyn_shared::guest::state::Single;
use orewyn_shared::guest::stateful_plugin::exports::orewyn::lifecycle::state::{
    Entry, Guest as StateGuest, ScopeKey,
};
use orewyn_shared::guest::stateful_plugin::exports::orewyn::plugin::entry::{
    Guest, Requirements, ScopeContext, TickInput, TickOutput,
};
use orewyn_shared::guest::stateful_plugin::orewyn::status::ping::Span;

orewyn_shared::ping_decisions!(stateful_plugin);

static STATE: Single<State> = Single::new();

#[derive(Default)]
struct State {
    count: u32,
    ballast: usize,
    world: String,
    mode: String,
}

/// The size of the extra state of an ID ending in `/ballast-N`, for the benchmarks.
fn ballast_of(id: &str) -> usize {
    id.rsplit('/')
        .next()
        .and_then(|m| m.strip_prefix("ballast-"))
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

struct Counter;

impl Guest for Counter {
    fn init(id: String) -> Result<Requirements, String> {
        STATE.with(State::default, |s| {
            s.ballast = ballast_of(&id);
            s.mode = id.rsplit('/').next().unwrap_or_default().into();
        });
        Ok(Requirements {
            reads: Vec::new(),
            contracts: Vec::new(),
        })
    }

    fn start(context: ScopeContext) -> Result<(), String> {
        STATE.with(State::default, |s| s.world = context.world_name);
        Ok(())
    }

    fn tick(input: TickInput) -> Result<TickOutput, String> {
        let decided = STATE.with(State::default, |s| {
            ping_batch(&input, |_| {
                s.count += 1;
                PingDecision {
                    motd: Some(vec![Span {
                        text: format!("v2 frame {}", s.count),
                        color: None,
                        style: 0,
                        extra: None,
                    }]),
                    ..PingDecision::default()
                }
            })
        });
        Ok(TickOutput {
            writes: Vec::new(),
            commands: Vec::new(),
            decided,
            verdict: None,
        })
    }
}

impl StateGuest for Counter {
    fn save() -> Result<Vec<Entry>, String> {
        STATE.with(State::default, |s| {
            let key = if s.world.is_empty() {
                ScopeKey::Instance
            } else {
                ScopeKey::World(s.world.clone())
            };
            Ok(vec![Entry {
                key,
                bytes: {
                    let mut b = s.count.to_le_bytes().to_vec();
                    b.resize(4 + s.ballast, 0);
                    b
                },
            }])
        })
    }

    fn restore(_from_version: String, entries: Vec<Entry>) -> Result<(), String> {
        let count: u32 = entries
            .iter()
            .filter_map(|e| <[u8; 4]>::try_from(e.bytes.get(..4).unwrap_or_default()).ok())
            .map(u32::from_le_bytes)
            .sum();
        let mode = STATE.with(State::default, |s| s.mode.clone());
        match mode.as_str() {
            "restore-error" => return Err("restore refuses the state".into()),
            "restore-trap" => panic!("restore traps"),
            "restore-hang" => loop {
                core::hint::spin_loop();
            },
            "restore-slow" => {
                let mut x = 1u64;
                for i in 0..4_000_000u64 {
                    x = core::hint::black_box(x.wrapping_mul(6364136223846793005).wrapping_add(i));
                }
                core::hint::black_box(x);
            }
            _ => {}
        }
        STATE.with(State::default, |s| s.count = count);
        Ok(())
    }
}

orewyn_shared::guest::stateful_plugin::export!(Counter with_types_in orewyn_shared::guest::stateful_plugin);
