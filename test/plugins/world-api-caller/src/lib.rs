//! Calls `test:world-api/api` for each player that enters and tells the
//! player what the provider's copy answered. A plugin that also decides the
//! status ping tries the same calls there, where neither is read-only, and
//! shows the refusals in the MOTD.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use orewyn_shared::guest::world_api_caller::exports::orewyn::plugin::entry::{
    Guest as Entry, Requirements, ScopeContext, TickInput, TickOutput,
};
use orewyn_shared::guest::world_api_caller::host::players::message;
use orewyn_shared::guest::world_api_caller::host::types::handles::PlayerHandle;
use orewyn_shared::guest::world_api_caller::orewyn::status::ping::Span;
use orewyn_shared::guest::world_api_caller::test::world_api::api;

orewyn_shared::ping_decisions!(world_api_caller);

/// What the host says to a contract call and to a writing host call in Decide.
/// The handle points at nobody: the host refuses before it looks at it.
fn refusals() -> PingDecision {
    let nobody = PlayerHandle {
        slot: 0,
        generation: 0,
    };
    let contract = api::where_is(nobody).err().unwrap_or_default();
    let host = message::send(nobody, "from decide")
        .err()
        .unwrap_or_default();
    PingDecision {
        motd: Some(alloc::vec![Span {
            text: [contract, host].join(" | ").to_string(),
            color: None,
            style: 0,
            extra: None,
        }]),
        ..PingDecision::default()
    }
}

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
            .filter(|e| e.event == "orewyn:world/player-entered")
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
            decided: ping_batch(&input, |_| refusals()),
            verdict: None,
        })
    }
}

orewyn_shared::guest::world_api_caller::export!(Caller with_types_in orewyn_shared::guest::world_api_caller);
