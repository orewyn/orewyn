//! Provides `test:world-api/api` at world scope: each copy answers with its own world.
#![no_std]
extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::guest::state::Single;
use orewyn_shared::guest::world_api_provider::exports::orewyn::plugin::entry::{
    Guest as Entry, Requirements, ScopeContext, TickInput, TickOutput,
};
use orewyn_shared::guest::world_api_provider::exports::test::world_api::api::{
    Guest as Api, PlayerHandle, WorldHandle,
};
use orewyn_shared::guest::world_api_provider::host::worlds::read;

static WORLD: Single<String> = Single::new();

struct Provider;

impl Entry for Provider {
    fn init(_id: String) -> Result<Requirements, String> {
        Ok(Requirements {
            reads: Vec::new(),
            contracts: Vec::new(),
        })
    }

    fn start(context: ScopeContext) -> Result<(), String> {
        WORLD.with(String::new, |w| *w = context.world_name);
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
    fn where_is(_who: PlayerHandle) -> Result<String, String> {
        Ok(WORLD.with(String::new, |w| w.clone()))
    }

    fn answer_for(_target: WorldHandle) -> Result<String, String> {
        Ok(WORLD.with(String::new, |w| w.clone()))
    }

    fn players(target: WorldHandle, times: u32) -> Result<u32, String> {
        (0..times).try_fold(0, |_, _| read::player_count(target))
    }
}

orewyn_shared::guest::world_api_provider::export!(Provider with_types_in orewyn_shared::guest::world_api_provider);
