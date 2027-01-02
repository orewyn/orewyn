use std::sync::Mutex;

use super::*;

const WORLDS: [&str; 2] = ["a", "b"];
const COUNT: &str = "test:count";

fn filled(worlds: &[&str]) -> (Store, Staged) {
    let (mut store, mut staged) = (Store::new(), Staged::default());
    store.define(COUNT, 1).expect("a new component");
    let names: Vec<String> = worlds.iter().map(|&w| w.to_owned()).collect();
    staged.fill(&mut store, names.iter());
    staged.begin(&store);
    (store, staged)
}

/// What each world gets when `a` and `b` take `10 * STOCK` IDs each, in the given turns.
fn taken(turns: impl Iterator<Item = usize>) -> [Vec<EntityId>; 2] {
    let (mut store, mut staged) = filled(&WORLDS);
    let mut got = [Vec::new(), Vec::new()];
    for world in turns {
        got[world].push(staged.spawn(&mut store, WORLDS[world]));
    }
    got
}

#[test]
fn the_ids_of_a_world_do_not_depend_on_who_takes_first() {
    let each = 10 * STOCK;
    let a_first = taken((0..2 * each).map(|i| usize::from(i >= each)));
    let in_turns = taken((0..2 * each).map(|i| i % 2));
    assert_eq!(a_first, in_turns);
    let mut all: Vec<_> = a_first.concat();
    all.sort_unstable();
    all.dedup();
    assert_eq!(all.len(), 2 * each);
}

/// What each world gets when `workers` threads take for the two worlds at once.
fn taken_on(workers: usize) -> [Vec<EntityId>; 2] {
    let (store, staged) = filled(&WORLDS);
    let shared = Mutex::new((store, staged, [Vec::new(), Vec::new()]));
    std::thread::scope(|scope| {
        for worker in 0..workers {
            let shared = &shared;
            scope.spawn(move || {
                for turn in (worker..2 * 10 * STOCK).step_by(workers) {
                    let (store, staged, got) = &mut *shared.lock().expect("no worker panics");
                    got[turn % 2].push(staged.spawn(store, WORLDS[turn % 2]));
                }
            });
        }
    });
    shared.into_inner().expect("no worker panics").2
}

#[test]
fn ten_times_the_stock_gives_the_same_ids_on_1_and_4_workers() {
    assert_eq!(taken_on(1), taken_on(4));
}

#[test]
fn a_step_reads_what_it_wrote_and_the_store_hears_of_it_at_the_end() {
    let (mut store, mut staged) = filled(&WORLDS);
    let second = staged.spawn(&mut store, "b");
    let first = staged.spawn(&mut store, "a");
    staged
        .set(&mut store, "b", (second, COUNT), &[7])
        .expect("the step spawned it");
    assert_eq!(staged.get(&store, "b", (second, COUNT)), Some(&[7][..]));
    assert_eq!(staged.rows_of(&store, "b", second).len(), 1);
    assert!(store.entities().is_empty());
    staged.apply(&mut store, &SharedHandles::new());
    assert_eq!(store.entities(), [first, second]);
    assert_eq!(store.get(second, COUNT), Some(&[7][..]));
}

#[test]
fn one_world_numbers_as_the_store_does() {
    let (mut store, mut staged) = filled(&["a"]);
    let ids: Vec<_> = (0..3).map(|_| staged.spawn(&mut store, "a").0).collect();
    staged.apply(&mut store, &SharedHandles::new());
    assert_eq!(ids, [1, 2, 3]);
    assert_eq!(store.spawn(), EntityId(4));
}

#[test]
fn a_world_holds_as_many_as_it_has_used_in_a_tick() {
    let (mut store, mut staged) = filled(&WORLDS);
    for _ in 0..3 * STOCK {
        staged.spawn(&mut store, "a");
    }
    staged.apply(&mut store, &SharedHandles::new());
    let names = WORLDS.map(str::to_owned);
    staged.fill(&mut store, names.iter());
    let reserved = store.spawn().0;
    staged.begin(&store);
    let ids: Vec<_> = (0..3 * STOCK)
        .map(|_| staged.spawn(&mut store, "a").0)
        .collect();
    assert!(ids.iter().all(|&id| id < reserved));
}

#[test]
fn what_a_step_holds_comes_out_in_the_order_of_the_worlds() {
    let (mut store, mut staged) = filled(&["a", "b"]);
    let held = |name: &str| Held::ForgetScores(name.to_owned());
    assert!(staged.hold("b", held("second")).is_none());
    assert!(staged.hold("a", held("first")).is_none());
    staged.apply(&mut store, &SharedHandles::new());
    let taken: Vec<String> = staged.take_held().into_iter().map(|(w, _)| w).collect();
    assert_eq!(taken, ["a", "b"]);
    // Outside a step it comes back, to be carried out at once.
    assert!(staged.hold("a", held("now")).is_some());
}
