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

use loam_guest::state::Single;
use loam_guest::stateful_plugin::exports::loam::lifecycle::state::{
    Entry, Guest as StateGuest, ScopeKey,
};
use loam_guest::stateful_plugin::exports::loam::plugin::entry::{
    Guest, Requirements, ScopeContext, TickInput, TickOutput,
};
use loam_guest::stateful_plugin::loam::status::ping::Span;

loam_guest::ping_decisions!(stateful_plugin);

static STATE: Single<State> = Single::new();

#[derive(Default)]
struct State {
    count: u32,
    world: String,
    mode: String,
}

struct Counter;

impl Guest for Counter {
    fn init(id: String) -> Result<Requirements, String> {
        STATE.with(State::default, |s| {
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
                bytes: s.count.to_le_bytes().to_vec(),
            }])
        })
    }

    fn restore(_from_version: String, entries: Vec<Entry>) -> Result<(), String> {
        let count: u32 = entries
            .iter()
            .filter_map(|e| <[u8; 4]>::try_from(e.bytes.as_slice()).ok())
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

loam_guest::stateful_plugin::export!(Counter with_types_in loam_guest::stateful_plugin);
