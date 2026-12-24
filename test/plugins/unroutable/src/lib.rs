//! Provides a contract with a function that has no handle.
#![no_std]
extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::guest::unroutable_provider::exports::orewyn::plugin::entry::{
    Guest as Entry, Requirements, ScopeContext, TickInput, TickOutput,
};
use orewyn_shared::guest::unroutable_provider::exports::test::unroutable::api::Guest as Api;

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
    fn ping(n: u32) -> Result<u32, String> {
        Ok(n)
    }
}

orewyn_shared::guest::unroutable_provider::export!(Provider with_types_in orewyn_shared::guest::unroutable_provider);
