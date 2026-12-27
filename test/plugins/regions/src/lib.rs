//! The load plugin of the `core:cores` benchmark: `test:region-work-N` spends about N thousand
//! steps of arithmetic for every two players in each tick.
#![no_std]
extern crate alloc;

use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use g::exports::orewyn::plugin::entry::{Guest, Requirements, TickInput, TickOutput};
use orewyn_shared::guest::state::Single;
use orewyn_shared::guest::world_plugin as g;

/// The thousands of steps of this plugin, from its ID.
static WORK: Single<u32> = Single::new();

struct Work;

/// Burns about `thousands` thousand steps of arithmetic.
fn spin(thousands: u32) {
    let mut x = 1u64;
    for i in 0..u64::from(thousands) * 1000 {
        x = core::hint::black_box(x.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(i));
    }
    core::hint::black_box(x);
}

impl Guest for Work {
    fn init(id: String) -> Result<Requirements, String> {
        let thousands = id
            .rsplit('-')
            .next()
            .and_then(|n| n.parse().ok())
            .unwrap_or(1);
        WORK.with(|| 0, |w| *w = thousands);
        Ok(Requirements {
            reads: vec!["host:player/profile".to_string()],
            contracts: Vec::new(),
            ticks: false,
        })
    }

    fn start() -> Result<(), String> {
        Ok(())
    }

    fn tick(input: TickInput) -> Result<TickOutput, String> {
        let players = input.queries.iter().map(|q| q.rows).sum::<u32>();
        let thousands = WORK.with(|| 0, |w| *w);
        for _ in 0..players.div_ceil(2) {
            spin(thousands);
        }
        Ok(TickOutput {
            writes: Vec::new(),
            commands: Vec::new(),
            decided: Vec::new(),
            verdict: None,
        })
    }
}

g::export!(Work with_types_in orewyn_shared::guest::world_plugin);
