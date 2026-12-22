//! Version 2 of the reload test plugin without state hooks: it counts
//! pings in memory and shows "v2 frame N". A reload loses the count.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use loam_guest::logging_extension::exports::loam::plugin::entry::{
    Guest, Requirements, ScopeContext, TickInput, TickOutput,
};
use loam_guest::logging_extension::loam::status::ping::Span;
use loam_guest::state::Single;

loam_guest::ping_decisions!(logging_extension);

static STATE: Single<u32> = Single::new();

struct Plain;

impl Guest for Plain {
    fn init(_id: String) -> Result<Requirements, String> {
        Ok(Requirements {
            reads: Vec::new(),
            contracts: Vec::new(),
        })
    }

    fn start(_context: ScopeContext) -> Result<(), String> {
        Ok(())
    }

    fn tick(input: TickInput) -> Result<TickOutput, String> {
        let decided = STATE.with(
            || 0,
            |count| {
                ping_batch(&input, |_| {
                    *count += 1;
                    PingDecision {
                        motd: Some(vec![Span {
                            text: format!("v2 frame {count}"),
                            color: None,
                            style: 0,
                        }]),
                        ..PingDecision::default()
                    }
                })
            },
        );
        Ok(TickOutput {
            writes: Vec::new(),
            commands: Vec::new(),
            decided,
            verdict: None,
        })
    }
}

loam_guest::logging_extension::export!(Plain with_types_in loam_guest::logging_extension);
