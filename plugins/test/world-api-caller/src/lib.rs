//! Calls `test:world-api/api` for each player that enters and tells the
//! player what the provider's copy answered.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use loam_guest::world_api_caller::exports::loam::plugin::entry::{
    Guest as Entry, Requirements, ScopeContext, TickInput, TickOutput,
};
use loam_guest::world_api_caller::host::players::message;
use loam_guest::world_api_caller::test::world_api::api;

struct Caller;

impl Entry for Caller {
    fn init(_id: String) -> Result<Requirements, String> {
        Ok(Requirements {
            reads: Vec::new(),
            contracts: alloc::vec![String::from("test:world-api/api")],
        })
    }

    fn start(_context: ScopeContext) -> Result<(), String> {
        Ok(())
    }

    fn tick(input: TickInput) -> Result<TickOutput, String> {
        for e in input
            .events
            .iter()
            .filter(|e| e.event == "loam:world/player-entered")
        {
            let text = match api::where_is(e.player) {
                Ok(w) => format!("api answers from {w}"),
                Err(err) => format!("api failed: {err}"),
            };
            let _ = message::send(e.player, &text);
        }
        Ok(TickOutput {
            writes: Vec::new(),
            commands: Vec::new(),
            decided: Vec::new(),
            verdict: None,
        })
    }
}

loam_guest::world_api_caller::export!(Caller with_types_in loam_guest::world_api_caller);
