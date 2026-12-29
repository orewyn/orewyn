//! Version 1 of the component test plugin: it writes `test:score`, four
//! bytes, 42 for every player, and shows how many rows it wrote.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use orewyn_shared::guest::stateful_plugin::exports::orewyn::lifecycle::state::Guest as StateGuest;
use orewyn_shared::guest::stateful_plugin::exports::orewyn::plugin::entry::{
    Guest, Requirements, TickInput, TickOutput,
};
use orewyn_shared::guest::stateful_plugin::orewyn::plugin::send;
use orewyn_shared::guest::stateful_plugin::orewyn::plugin::types::WriteColumn;

orewyn_shared::ping_decisions!(stateful_plugin);

struct Scores;

impl Guest for Scores {
    fn init(_id: String) -> Result<Requirements, String> {
        Ok(Requirements {
            reads: vec![String::from("host:player/profile")],
            contracts: Vec::new(),
            ticks: false,
        })
    }

    fn start() -> Result<(), String> {
        Ok(())
    }

    fn tick(input: TickInput) -> Result<TickOutput, String> {
        let rows = input.queries.first().map_or(0, |q| q.rows as usize);
        // A decide call is read-only: write in the other ticks.
        if input.decide.is_empty() && rows > 0 {
            let mut data = Vec::new();
            for _ in 0..rows {
                data.extend_from_slice(&42u32.to_le_bytes());
            }
            send::write(&WriteColumn {
                query: String::from("players"),
                component: String::from("test:score"),
                data,
            })?;
        }
        let decided = ping_batch(&input, |_| PingDecision::motd(format!("v1 scores {rows}")));
        Ok(TickOutput {
            decided,
            verdict: None,
        })
    }
}

impl StateGuest for Scores {
    fn save() -> Result<Vec<u8>, String> {
        Ok(Vec::new())
    }

    fn restore(_from_version: String, _state: Vec<u8>) -> Result<(), String> {
        Ok(())
    }
}

orewyn_shared::guest::stateful_plugin::export!(Scores with_types_in orewyn_shared::guest::stateful_plugin);
