//! Version 1 of the component test plugin: it writes `test:score`, four
//! bytes, 42 for every player, and shows how many rows it wrote.
#![no_std]
extern crate alloc;

use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use loam_guest::stateful_plugin::exports::loam::lifecycle::state::{Entry, Guest as StateGuest};
use loam_guest::stateful_plugin::exports::loam::plugin::entry::{
    Guest, Requirements, ScopeContext, TickInput, TickOutput,
};
use loam_guest::stateful_plugin::loam::plugin::types::WriteColumn;
use loam_guest::stateful_plugin::loam::status::ping::Span;

loam_guest::ping_decisions!(stateful_plugin);

struct Scores;

impl Guest for Scores {
    fn init(_id: String) -> Result<Requirements, String> {
        Ok(Requirements {
            reads: vec![String::from("host:player/profile")],
            contracts: Vec::new(),
        })
    }

    fn start(_context: ScopeContext) -> Result<(), String> {
        Ok(())
    }

    fn tick(input: TickInput) -> Result<TickOutput, String> {
        let rows = input.queries.first().map_or(0, |q| q.rows as usize);
        // A decide call is read-only: write in the other ticks.
        let rows_to_write = if input.decide.is_empty() { rows } else { 0 };
        let mut data = Vec::new();
        for _ in 0..rows_to_write {
            data.extend_from_slice(&42u32.to_le_bytes());
        }
        let decided = ping_batch(&input, |_| PingDecision {
            motd: Some(vec![Span {
                text: format!("v1 scores {rows}"),
                color: None,
                style: 0,
            }]),
            ..PingDecision::default()
        });
        Ok(TickOutput {
            writes: if rows_to_write == 0 {
                Vec::new()
            } else {
                vec![WriteColumn {
                    query: String::from("players"),
                    component: String::from("test:score"),
                    data,
                }]
            },
            commands: Vec::new(),
            decided,
            verdict: None,
        })
    }
}

impl StateGuest for Scores {
    fn save() -> Result<Vec<Entry>, String> {
        Ok(Vec::new())
    }

    fn restore(_from_version: String, _entries: Vec<Entry>) -> Result<(), String> {
        Ok(())
    }
}

loam_guest::stateful_plugin::export!(Scores with_types_in loam_guest::stateful_plugin);
