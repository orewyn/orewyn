//! The region-scope test plugin with hooks: it carries its arrivals count
//! across merges and splits of regions.
#![no_std]
extern crate alloc;

use orewyn_shared::guest::region_plugin as g;

include!("../../regions/src/logic.rs");

struct Regions;

impl g::exports::orewyn::plugin::entry::Guest for Regions {
    fn init(id: String) -> Result<Requirements, String> {
        init(id)
    }

    fn start(context: ScopeContext) -> Result<(), String> {
        start(context)
    }

    fn tick(input: TickInput) -> Result<TickOutput, String> {
        tick(input)
    }
}

/// The state that crosses a merge or a split: the arrivals as four bytes.
fn arrivals() -> Vec<u8> {
    STATE.with(new, |s| s.arrivals.to_le_bytes().to_vec())
}

fn count(bytes: &[u8]) -> u32 {
    bytes
        .get(..4)
        .map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .unwrap_or(0)
}

impl g::exports::host::scope::region_hooks::Guest for Regions {
    fn merge_out() -> Result<Vec<u8>, String> {
        Ok(arrivals())
    }

    fn merge_in(_source: u64, state: Vec<u8>) -> Result<(), String> {
        STATE.with(new, |s| s.arrivals += count(&state));
        Ok(())
    }

    fn split_out(_target: u64, _sections: Vec<u8>) -> Result<Vec<u8>, String> {
        Ok(arrivals())
    }

    fn split_in(_source: u64, state: Vec<u8>) -> Result<(), String> {
        STATE.with(new, |s| s.arrivals = count(&state));
        Ok(())
    }
}

orewyn_shared::guest::region_plugin::export!(Regions with_types_in orewyn_shared::guest::region_plugin);
