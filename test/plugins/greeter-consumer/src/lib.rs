//! Calls `test:greeter/api` from its tick handler and shows the answer in the MOTD.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use orewyn_shared::guest::columns::handles;
use orewyn_shared::guest::greeter_consumer::exports::orewyn::plugin::entry::{
    Guest, Requirements, ScopeContext, TickInput, TickOutput,
};
use orewyn_shared::guest::greeter_consumer::host::types::handles::PlayerHandle;
use orewyn_shared::guest::greeter_consumer::orewyn::status::ping::Span;

orewyn_shared::ping_decisions!(greeter_consumer);
use orewyn_shared::guest::greeter_consumer::test::greeter::api;

/// The handle of the first player, kept while the query rows are unchanged.
static FIRST: orewyn_shared::guest::state::Single<Option<orewyn_shared::guest::columns::Handle>> =
    orewyn_shared::guest::state::Single::new();

struct Consumer;

impl Guest for Consumer {
    fn init(_id: String) -> Result<Requirements, String> {
        Ok(Requirements {
            reads: vec!["host:player/profile".to_string()],
            contracts: vec!["test:greeter/api".to_string()],
        })
    }

    fn start(_context: ScopeContext) -> Result<(), String> {
        Ok(())
    }

    fn tick(input: TickInput) -> Result<TickOutput, String> {
        let seen = input
            .queries
            .first()
            .and_then(|q| handles(&q.handles).first().copied());
        let first = FIRST.with(
            || None,
            |kept| {
                if !input.queries.first().is_some_and(|q| q.handles_unchanged) {
                    *kept = seen;
                }
                *kept
            },
        );
        let decided = ping_batch(&input, |_| PingDecision {
            motd: Some(vec![Span {
                text: line(first),
                color: None,
                style: 0,
                extra: None,
            }]),
            ..PingDecision::default()
        });
        Ok(TickOutput {
            writes: Vec::new(),
            commands: Vec::new(),
            decided,
            verdict: None,
        })
    }
}

/// The greeting and the call count, or the fallback when a call fails.
fn line(first: Option<orewyn_shared::guest::columns::Handle>) -> String {
    let greeting = match first {
        Some(h) => api::greet(
            PlayerHandle {
                slot: h.slot,
                generation: h.generation,
            },
            "hello",
        ),
        None => Ok("hello nobody".to_string()),
    };
    match (greeting, api::count()) {
        (Ok(g), Ok(n)) => format!("{g} #{n}"),
        _ => "fallback: no greeter".to_string(),
    }
}

orewyn_shared::guest::greeter_consumer::export!(Consumer with_types_in orewyn_shared::guest::greeter_consumer);
