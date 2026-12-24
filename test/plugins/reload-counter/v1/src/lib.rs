//! Version 1 of the reload test plugin: it counts status pings and shows
//! the count in the MOTD ("v1 frame N"). It saves the count as its state.
//! The plugin `.../trapper` traps at ping 6; `.../poison` does too, and its
//! `restore` traps when it is handed a count of 5: the tests of the restore
//! after a trap.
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
    trapper: bool,
    poison: bool,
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
            s.poison = id.ends_with("/poison");
            s.trapper = s.poison || id.ends_with("/trapper");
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
                assert!(!(s.trapper && s.count == 6), "ping six traps");
                PingDecision {
                    motd: Some(vec![Span {
                        text: format!("v1 frame {}", s.count),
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
        STATE.with(State::default, |s| {
            s.count = entries
                .iter()
                .filter_map(|e| <[u8; 4]>::try_from(e.bytes.get(..4).unwrap_or_default()).ok())
                .map(u32::from_le_bytes)
                .sum();
            assert!(
                !(s.poison && s.count == 5),
                "restore traps on a count of five"
            );
            Ok(())
        })
    }
}

orewyn_shared::guest::stateful_plugin::export!(Counter with_types_in orewyn_shared::guest::stateful_plugin);
