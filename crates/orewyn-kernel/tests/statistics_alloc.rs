//! What counting `play_time` allocates while a plugin reads progress: at most the copy of the
//! list that the published view shares, and no text, however many counters a player has
//! (#3862).
//!
//! One test only: the counting allocator counts every thread.

use std::alloc::System;
use std::sync::Arc;

use orewyn_model::model::statistics::{StatIds, StatKeys, StatType, Statistics};
use stats_alloc::{INSTRUMENTED_SYSTEM, Region, StatsAlloc};

#[global_allocator]
static ALLOC: &StatsAlloc<System> = &INSTRUMENTED_SYSTEM;

const PLAYERS: usize = 100;
const TICKS: usize = 20;
const COUNTERS: i32 = 80;
const MINED: i32 = 1_000;
const PLAY_TIME: i32 = 1;

#[test]
fn counting_play_time_for_players_whose_view_is_held_allocates_at_most_twice_each() {
    let keys: StatKeys = (0..COUNTERS)
        .map(|n| (format!("minecraft:counter_{n}"), n))
        .collect();
    let blocks: StatKeys = (0..MINED)
        .map(|n| (format!("minecraft:block_{n}"), n))
        .collect();
    let ids = Arc::new(StatIds {
        keys: [
            (StatType::Custom, Arc::new(keys)),
            (StatType::Mined, Arc::new(blocks)),
        ]
        .into(),
        ..StatIds::default()
    });
    let mut players: Vec<Statistics> = (0..PLAYERS)
        .map(|_| {
            let mut statistics = Statistics::default();
            statistics.use_ids(&ids);
            for number in 0..COUNTERS {
                statistics.add_number(StatType::Custom, number, 1);
            }
            for number in 0..MINED {
                statistics.add_number(StatType::Mined, number, 1);
            }
            statistics
        })
        .collect();
    let mut view: Vec<Statistics> = players.iter().map(Statistics::frozen).collect();

    let mut allocations = 0;
    for _ in 0..TICKS {
        let region = Region::new(ALLOC);
        for statistics in &mut players {
            let value = statistics.add_number(StatType::Custom, PLAY_TIME, 1);
            assert!(value.is_some());
        }
        let made = region.change();
        allocations += made.allocations + made.reallocations;
        // The next view, which the count of the next tick must leave alone.
        view.clear();
        view.extend(players.iter().map(Statistics::frozen));
    }

    assert!(
        allocations <= 2 * PLAYERS * TICKS,
        "{allocations} allocations"
    );
    let ticks = i32::try_from(TICKS).unwrap_or_default();
    assert_eq!(view[0].get_number(StatType::Custom, PLAY_TIME), 1 + ticks);
}
