//! Provides `test:world-api/api`: the one copy answers with the world that a call names.
#![no_std]
extern crate alloc;

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::guest::world_api_provider::exports::orewyn::plugin::entry::{
    Guest as Entry, Requirements, TickInput, TickOutput,
};
use orewyn_shared::guest::world_api_provider::exports::test::world_api::api::{
    Guest as Api, PlayerHandle, WorldHandle,
};
use orewyn_shared::guest::world_api_provider::host::worlds::read;

struct Provider;

impl Entry for Provider {
    fn init(_id: String) -> Result<Requirements, String> {
        Ok(Requirements {
            reads: Vec::new(),
            contracts: Vec::new(),
        })
    }

    fn start() -> Result<(), String> {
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
    fn where_is(who: PlayerHandle) -> Result<String, String> {
        read::id(read::world_of(who)?)
    }

    fn answer_for(target: WorldHandle) -> Result<String, String> {
        read::id(target)
    }

    fn players(target: WorldHandle, times: u32) -> Result<u32, String> {
        (0..times).try_fold(0, |_, _| read::player_count(target))
    }
}

orewyn_shared::guest::world_api_provider::export!(Provider with_types_in orewyn_shared::guest::world_api_provider);
