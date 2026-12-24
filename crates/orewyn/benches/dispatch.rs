//! Trigger dispatch for 1 to 512 players, over the vanilla advancements.
//!
//! `dispatch/active` players have everything left to earn and get events that
//! complete nothing: the steady state of play. `dispatch/finished` players have
//! every advancement. `scan` checks every inventory criterion without the index,
//! as a measure of what the index saves; it is not a measure of the Java server.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::print_stderr,
    reason = "a benchmark"
)]

use std::hint::black_box;
use std::path::Path;

use criterion::{BenchmarkId, Criterion, Throughput, criterion_group, criterion_main};
use orewyn::vanilla::progress::predicate::NoExternal;
use orewyn::vanilla::progress::{Catalogue, Fact, Id, Progress, Timestamp, Trigger, TriggerEvent};

fn id(text: &str) -> Id {
    Id::parse(text).unwrap()
}

/// One tick of a busy player: a pickup, a biome check, a kill and the tick.
fn events() -> [TriggerEvent; 4] {
    let stack = Fact::item(id("dirt"), 1);
    let biome = Fact::record([("biome", Fact::Id(id("the_void")))]);
    [
        TriggerEvent::new(Trigger::InventoryChanged)
            .with("changed", stack.clone())
            .with("items", Fact::List(vec![stack]))
            .with("slots", Fact::record([("occupied", Fact::Number(0.0))])),
        TriggerEvent::new(Trigger::Location).with("player", Fact::record([("location", biome)])),
        TriggerEvent::new(Trigger::PlayerKilledEntity).with(
            "entity",
            Fact::record([("type", Fact::Id(id("armor_stand")))]),
        ),
        TriggerEvent::new(Trigger::Tick),
    ]
}

fn tick(catalogue: &Catalogue, players: &mut [Progress], events: &[TriggerEvent]) {
    for player in players {
        for event in events {
            black_box(player.handle(catalogue, event, Timestamp::utc(0), &NoExternal));
        }
    }
}

fn dispatch(c: &mut Criterion) {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla/26.4.1");
    if !dir.join("version.json").exists() {
        eprintln!("skipped: no data/vanilla (run `cargo xtask extract-data`)");
        return;
    }
    let catalogue = Catalogue::load(&dir).unwrap();
    let events = events();
    let mut active = Progress::new(&catalogue);
    tick(&catalogue, std::slice::from_mut(&mut active), &events);
    let mut finished = active.clone();
    for adv in catalogue.indices() {
        finished.grant_all(&catalogue, adv, Timestamp::utc(0));
    }
    let mut group = c.benchmark_group("dispatch");
    for players in [1_usize, 8, 64, 512] {
        group.throughput(Throughput::Elements(players as u64));
        for (name, player) in [("active", &active), ("finished", &finished)] {
            let mut all = vec![player.clone(); players];
            group.bench_function(BenchmarkId::new(name, players), |b| {
                b.iter(|| tick(&catalogue, &mut all, &events));
            });
        }
    }
    group.finish();

    let inventory: Vec<_> = catalogue
        .indices()
        .filter_map(|a| catalogue.advancement(a))
        .flat_map(orewyn::vanilla::progress::Advancement::criteria)
        .filter_map(|c| catalogue.criterion(c))
        .filter(|c| c.trigger == Trigger::InventoryChanged)
        .collect();
    let pickup = &events[0];
    c.bench_function("scan/inventory/1", |b| {
        b.iter(|| {
            for criterion in &inventory {
                black_box(
                    criterion
                        .conditions
                        .test(&pickup.facts, pickup, &NoExternal),
                );
            }
        });
    });
}

criterion_group!(benches, dispatch);
criterion_main!(benches);
