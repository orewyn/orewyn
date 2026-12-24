//! The region-scope test plugin without hooks: many behaviours, chosen by
//! the plugin ID that the host passes to `init`.
#![no_std]
extern crate alloc;

use orewyn_shared::guest::world_plugin as g;

include!("logic.rs");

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

orewyn_shared::guest::world_plugin::export!(Regions with_types_in orewyn_shared::guest::world_plugin);
