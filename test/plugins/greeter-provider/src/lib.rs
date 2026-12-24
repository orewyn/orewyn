//! Provides `test:greeter/api` from WebAssembly.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::guest::greeter_provider::exports::orewyn::plugin::entry::{
    Guest as Entry, Requirements, ScopeContext, TickInput, TickOutput,
};
use orewyn_shared::guest::greeter_provider::exports::test::greeter::api::{
    Guest as Api, PlayerHandle,
};
use orewyn_shared::guest::state::Single;

static CALLS: Single<u32> = Single::new();

struct Provider;

impl Entry for Provider {
    fn init(_id: String) -> Result<Requirements, String> {
        Ok(Requirements {
            reads: Vec::new(),
            contracts: Vec::new(),
        })
    }

    fn start(_context: ScopeContext) -> Result<(), String> {
        Ok(())
    }

    fn tick(_input: TickInput) -> Result<TickOutput, String> {
        Ok(TickOutput {
            writes: Vec::new(),
            commands: Vec::new(),
            decided: Vec::new(),
            verdict: None,
        })
    }
}

impl Api for Provider {
    fn greet(who: PlayerHandle, greeting: String) -> Result<String, String> {
        Ok(format!("{greeting}, player {} (from wasm)", who.slot))
    }

    fn count() -> Result<u32, String> {
        Ok(CALLS.with(
            || 0,
            |n| {
                *n += 1;
                *n
            },
        ))
    }
}

orewyn_shared::guest::greeter_provider::export!(Provider with_types_in orewyn_shared::guest::greeter_provider);
