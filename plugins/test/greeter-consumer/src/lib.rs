//! Calls `test:greeter/api` from its tick handler and shows the answer in the MOTD.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use loam_guest::columns::handles;
use loam_guest::greeter_consumer::exports::loam::plugin::entry::{
    Guest, Requirements, ScopeContext, TickInput, TickOutput,
};
use loam_guest::greeter_consumer::host::types::handles::PlayerHandle;
use loam_guest::greeter_consumer::loam::status::ping::{PingDecision, Span};
use loam_guest::greeter_consumer::test::greeter::api;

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
        let first = input
            .queries
            .first()
            .and_then(|q| handles(&q.handles).first().copied());
        let mut decisions = Vec::new();
        for _ in &input.pings {
            decisions.push(PingDecision {
                motd: Some(vec![Span {
                    text: line(first),
                    color: None,
                    style: 0,
                }]),
                version_name: None,
                protocol: None,
                online: None,
                max: None,
                sample: None,
                favicon: None,
            });
        }
        Ok(TickOutput {
            writes: Vec::new(),
            commands: Vec::new(),
            decisions,
        })
    }
}

/// The greeting and the call count, or the fallback when a call fails.
fn line(first: Option<loam_guest::columns::Handle>) -> String {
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

loam_guest::greeter_consumer::export!(Consumer with_types_in loam_guest::greeter_consumer);
