//! A region-scope plugin that calls `test:greeter/api` from its tick handler.
//! The call is queued: the host answers it in the order of the regions.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use orewyn_shared::guest::columns::handles;
use orewyn_shared::guest::region_caller as g;
use orewyn_shared::guest::state::Single;

use g::exports::orewyn::plugin::entry::{Guest, Requirements, ScopeContext, TickInput, TickOutput};
use g::host::players::message;
use g::host::types::handles::PlayerHandle;
use g::test::greeter::api;

struct State {
    id: String,
    region: u64,
    seen: Vec<(u32, u32)>,
}

static STATE: Single<State> = Single::new();

fn new() -> State {
    State {
        id: String::new(),
        region: 0,
        seen: Vec::new(),
    }
}

struct Caller;

impl Guest for Caller {
    fn init(id: String) -> Result<Requirements, String> {
        STATE.with(new, |s| s.id = id);
        Ok(Requirements {
            reads: vec!["host:player/profile".to_string()],
            contracts: vec!["test:greeter/api".to_string()],
        })
    }

    fn start(context: ScopeContext) -> Result<(), String> {
        STATE.with(new, |s| s.region = context.region_key);
        Ok(())
    }

    fn tick(input: TickInput) -> Result<TickOutput, String> {
        STATE.with(new, |s| s.run(&input))
    }
}

impl State {
    fn run(&mut self, input: &TickInput) -> Result<TickOutput, String> {
        let out = TickOutput {
            writes: Vec::new(),
            commands: Vec::new(),
            decided: Vec::new(),
            verdict: None,
        };
        let Some(q) = input.queries.first() else {
            return Ok(out);
        };
        // For benchmarks: `test:region-caller-bench` calls once for each player, each tick.
        if self.id.ends_with("-bench") {
            for _ in handles(&q.handles) {
                let _ = api::count();
            }
            return Ok(out);
        }
        for h in handles(&q.handles) {
            if self.seen.contains(&(h.slot, h.generation)) {
                continue;
            }
            self.seen.push((h.slot, h.generation));
            // Two calls: a copy that is over `tick.max-call-rounds` gets the error from the second.
            let _ = api::count();
            let text = match api::count() {
                Ok(n) => format!("region {} call {n}", self.region),
                Err(e) => format!("region {} error {e}", self.region),
            };
            let _ = message::send(
                PlayerHandle {
                    slot: h.slot,
                    generation: h.generation,
                },
                &text,
            );
        }
        Ok(out)
    }
}

orewyn_shared::guest::region_caller::export!(Caller with_types_in orewyn_shared::guest::region_caller);
