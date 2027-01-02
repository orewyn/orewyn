//! Benchmark: what the step of loose items costs with 1,000 items on the ground and 1 or 50
//! players out of reach of all of them. The second should take at most 1.5 times the first.
//! Run with `cargo bench -p orewyn --features metrics --bench pickup` after
//! `cargo xtask extract-data`.

#![expect(
    clippy::unwrap_used,
    clippy::print_stdout,
    clippy::panic,
    dead_code,
    unused_imports,
    reason = "a benchmark prints"
)]

#[path = "../../orewyn-kernel/tests/it/common/mod.rs"]
mod common;
mod stand;

use std::sync::Arc;
use std::time::Duration;

use orewyn::kernel::{Deed, EntityDeed};
use orewyn::model::item::{ItemKind, ItemStack};
use stand::Stand;

const ITEMS: u32 = 1_000;
/// Fewer than a plugin may ask for in one tick.
const EACH_TICK: u32 = 50;
const TICKS: u32 = 400;

/// An item that does not stack, so that none merge.
fn sword() -> ItemStack {
    let kind: ItemKind = serde_json::from_value(serde_json::json!({
        "name": "minecraft:stone_sword", "id": 1, "max_stack": 1, "max_damage": 0,
        "equip": null, "tool": null, "fuel": 0,
    }))
    .unwrap();
    ItemStack::new(&Arc::new(kind), 1).unwrap()
}

/// The mean time of the step of loose items, in microseconds.
fn cost(players: usize) -> f64 {
    let mut made = 0;
    let mut loaded = 0;
    let mut stand = Stand::of(players, false, move |worlds| {
        // The chunks under the items load first.
        loaded += 1;
        if loaded < 60 {
            return;
        }
        let world = worlds.handles().ensure_world(worlds.default_world());
        for i in made..(made + EACH_TICK).min(ITEMS) {
            // 12 blocks and more from the spawn, where the players stand.
            let at = [
                12.0 + f64::from(i % 40) * 0.5,
                65.0,
                f64::from(i / 40) - 12.0,
            ];
            let deed = EntityDeed::Item {
                at,
                velocity: [0.0; 3],
                stack: Box::new(sword()),
                delay: 0,
            };
            let by = common::by();
            worlds.cause(&by, world, Deed::Entity(deed)).unwrap();
        }
        made = (made + EACH_TICK).min(ITEMS);
    });
    stand.load();
    let _ = stand.step_time("drops", 100);
    Duration::from_nanos(stand.step_time("drops", TICKS)).as_secs_f64() * 1e6
}

fn main() {
    let (one, many) = (cost(1), cost(50));
    println!("{ITEMS} items, 1 player: {one:.1} us a tick in `drops`");
    println!("{ITEMS} items, 50 players: {many:.1} us a tick in `drops`");
    println!("50 players take {:.2} times what 1 takes", many / one);
}
