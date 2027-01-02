//! The chunks ahead of a viewer who crossed a border.

use orewyn_shared::world::{ChunkPos, Status};

use super::super::ahead::{AFTER, KEEP};
use super::super::{Providers, Settings, WorldChunks};
use super::mock::{Dark, Test};
use super::{Arc, Pool, settings, world};

const VIEW: i32 = 2;

fn made(beside_ticks: bool) -> WorldChunks {
    let providers = Providers {
        spawning: None,
        mobs: None,
        generator: Some(Arc::new(Test { calls: 0.into() })),
        storage: None,
        lighting: Some(Arc::new(Dark)),
        blocks: Vec::new(),
        physics: None,
    };
    let settings = Settings {
        beside_ticks,
        view_distance: VIEW.unsigned_abs(),
        ..settings()
    };
    world(providers, settings)
}

fn at(x: i32) -> ChunkPos {
    ChunkPos { x, z: 0 }
}

/// The highest status that is wanted in the column `x`, through the middle row.
fn wanted(w: &WorldChunks, x: i32) -> Option<Status> {
    w.entries.get(&at(x)).and_then(|e| e.wants.status())
}

/// The farthest column east that is wanted at `features`.
fn finished_to(w: &WorldChunks) -> i32 {
    (0..20)
        .rev()
        .find(|&x| wanted(w, x) >= Some(Status::Features))
        .unwrap()
}

#[test]
fn a_viewer_that_crosses_a_border_wants_the_next_columns_below_full() {
    let mut w = made(true);
    w.set_viewers(&[at(0)], std::collections::BTreeMap::new());
    // A viewer that has not moved looks nowhere: the view and the margin that light reads.
    assert_eq!(finished_to(&w), VIEW + 1);
    w.set_viewers(&[at(1)], std::collections::BTreeMap::new());
    assert_eq!(finished_to(&w), 1 + VIEW + 2);
    assert_eq!(wanted(&w, 1 + VIEW), Some(Status::Full));
    assert_eq!(wanted(&w, 1 + VIEW + 1), Some(Status::Features));
    assert_eq!(wanted(&w, 1 + VIEW + 2), Some(Status::Features));
}

#[test]
fn what_only_the_look_ahead_wants_is_queued_after_all_the_rest() {
    let mut w = made(true);
    w.set_viewers(&[at(0)], std::collections::BTreeMap::new());
    w.set_viewers(&[at(1)], std::collections::BTreeMap::new());
    w.load(&Pool::single());
    let queued = |w: &WorldChunks, x| w.entries.get(&at(x)).and_then(|e| e.queued);
    let far = at(1 + VIEW + 2);
    // Its first steps are ones that the view waits for.
    assert!(queued(&w, far.x) < Some(AFTER));
    // Past what the view needs of it, only the look ahead waits.
    let now = w.entries.get(&far).and_then(|e| e.wants.now()).unwrap();
    assert!(now < Status::Features);
    w.entries
        .get_mut(&far)
        .and_then(|e| e.edit())
        .unwrap()
        .status = now;
    w.requeue(far);
    assert!(queued(&w, far.x) >= Some(AFTER));
    // The viewer gets there: the column moves up in the queue.
    w.set_viewers(&[at(2)], std::collections::BTreeMap::new());
    assert!(queued(&w, far.x) < Some(AFTER));
}

#[test]
fn the_look_ahead_ends_for_a_viewer_that_stands_leaves_or_jumps() {
    let far = at(1 + VIEW + 2);
    let ahead = |w: &WorldChunks| w.entries.get(&far).and_then(|e| e.wants.status());

    let mut w = made(true);
    let pool = Pool::single();
    w.tick(&pool, &[at(0)]);
    w.tick(&pool, &[at(1)]);
    for _ in 1..KEEP {
        w.tick(&pool, &[at(1)]);
    }
    assert!(ahead(&w).is_some_and(|s| s >= Status::Features));
    w.tick(&pool, &[at(1)]);
    assert!(ahead(&w) < Some(Status::Features));

    let mut w = made(true);
    w.set_viewers(&[at(0)], std::collections::BTreeMap::new());
    w.set_viewers(&[at(1)], std::collections::BTreeMap::new());
    w.set_viewers(&[], std::collections::BTreeMap::new());
    assert!(w.entries.values().all(|e| e.wants.status().is_none()));

    let mut w = made(true);
    w.set_viewers(&[at(0)], std::collections::BTreeMap::new());
    w.set_viewers(&[at(5)], std::collections::BTreeMap::new());
    assert_eq!(finished_to(&w), 5 + VIEW + 1);
}

#[test]
fn nothing_is_looked_ahead_at_where_the_steps_run_in_the_tick() {
    let mut w = made(false);
    w.set_viewers(&[at(0)], std::collections::BTreeMap::new());
    w.set_viewers(&[at(1)], std::collections::BTreeMap::new());
    assert_eq!(finished_to(&w), 1 + VIEW + 1);
}

/// Runs only the steps that are handed out while no thread is idle.
fn busy(w: &mut WorldChunks) {
    let engines = Arc::clone(&w.engines);
    w.load(&Pool::single());
    for _ in 0..500 {
        let jobs = w.ready_jobs(10_000, 0);
        for mut job in jobs {
            job.run(&engines);
            w.apply(job);
        }
    }
    assert!(w.ready_jobs(10_000, 0).is_empty(), "steps never ran out");
}

fn second_viewer_missing(walks: bool) -> usize {
    let generator = Arc::new(super::writes::Spill::default());
    let providers = Providers {
        generator: Some(generator),
        lighting: Some(Arc::new(Dark)),
        ..Providers::default()
    };
    let mut w = world(
        providers,
        Settings {
            beside_ticks: true,
            view_distance: VIEW.unsigned_abs(),
            ..settings()
        },
    );
    w.set_viewers(&[at(i32::from(!walks))], std::collections::BTreeMap::new());
    busy(&mut w);
    w.set_viewers(&[at(1)], std::collections::BTreeMap::new());
    busy(&mut w);
    let second = 1 + 2 * VIEW + 4;
    w.set_viewers(&[at(1), at(second)], std::collections::BTreeMap::new());
    busy(&mut w);
    let square = super::super::writes::square(at(second), VIEW);
    square.filter(|p| w.full(*p).is_none()).count()
}

#[test]
fn what_is_ahead_of_one_viewer_holds_up_no_other() {
    assert_eq!(second_viewer_missing(false), 0, "control");
    assert_eq!(second_viewer_missing(true), 0, "behind the look ahead");
}

#[test]
fn a_walk_that_holds_up_nothing_leaves_the_look_ahead_to_idle_threads() {
    let mut w = made(true);
    let far = at(1 + VIEW + 2);
    w.set_viewers(&[at(0)], std::collections::BTreeMap::new());
    busy(&mut w);
    w.set_viewers(&[at(1)], std::collections::BTreeMap::new());
    busy(&mut w);
    assert!(w.get(far).is_none_or(|c| c.status < Status::Features));
}
