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
use orewyn_shared::guest::world_api_provider::host::entities::write as entities;
use orewyn_shared::guest::world_api_provider::host::players::state;
use orewyn_shared::guest::world_api_provider::host::worlds::read;

struct Provider;

impl Entry for Provider {
    fn init(_id: String) -> Result<Requirements, String> {
        Ok(Requirements {
            reads: Vec::new(),
            contracts: Vec::new(),
            ticks: false,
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

    fn moves(target: WorldHandle, times: u32) -> Result<u32, String> {
        // A second call finds the entity there.
        let _ = entities::spawn(target, 1, "armor_stand", 0.5, 64.0, 0.5, 90.0, 0.0);
        for i in 0..times {
            entities::teleport(target, 1, f64::from(i % 16), 64.0, 0.5, 90.0, 0.0)?;
        }
        Ok(times)
    }

    fn health(who: PlayerHandle, times: u32) -> Result<u32, String> {
        (0..times).try_fold(0, |_, _| Ok(state::vitals(who)?.health as u32))
    }
}

orewyn_shared::guest::world_api_provider::export!(Provider with_types_in orewyn_shared::guest::world_api_provider);
