//! The batched service: worker counts, the work limit and the cache.
#![allow(clippy::expect_used, reason = "tests")]

use crate::kernel::path_common;

use orewyn::kernel::path::{MapWorld, Mode, PathBlock, PathRequest, PathService};
use orewyn::kernel::{EntityId, Pool};
use path_common::{at, request, walled};

/// A 48 by 48 floor with walls scattered by a fixed rule.
fn maze() -> MapWorld {
    let rows: Vec<String> = (0..48)
        .map(|z| {
            (0..48)
                .map(|x| match (x * 7 + z * 13 + x * z) % 11 {
                    0 | 1 => '#',
                    2 => '~',
                    _ => '.',
                })
                .collect()
        })
        .collect();
    let rows: Vec<&str> = rows.iter().map(String::as_str).collect();
    walled(&rows, 2)
}

fn crowd(count: u64) -> Vec<PathRequest> {
    (0..count)
        .map(|i| {
            let n = i32::try_from(i).expect("small");
            let mode = if i % 5 == 0 { Mode::Fly } else { Mode::Walk };
            let from = at(n * 5 % 47, 1, n * 11 % 47);
            let to = at(n * 17 % 47, 1, n * 3 % 47);
            let mut r = request(mode, from, to);
            r.entity = EntityId(count - i);
            r
        })
        .collect()
}

fn service(requests: Vec<PathRequest>) -> PathService {
    let mut service = PathService::new(10_000, 100);
    for r in requests {
        service.submit(r).expect("room");
    }
    service
}

#[test]
fn one_and_four_workers_give_the_same_ticks() {
    let world = maze();
    let run = |workers| {
        let pool = Pool::new(workers).expect("threads");
        let mut service = service(crowd(300));
        let mut ticks = Vec::new();
        while service.pending() > 0 {
            ticks.push(service.run(&world, &pool, 5_000));
        }
        ticks
    };
    let one = run(1);
    assert!(one.len() > 1, "the limit must split the work");
    assert_eq!(one, run(4));
}

#[test]
fn the_limit_defers_work_and_results_are_in_entity_order() {
    let world = maze();
    let pool = Pool::single();
    let mut service = service(crowd(200));
    assert_eq!(service.run(&world, &pool, 1).len(), 1, "one search");
    let first = service.run(&world, &pool, 2_000);
    let spent: u64 = first.iter().map(|o| u64::from(o.work)).sum();
    // The budget is passed by less than one search of 256 nodes.
    assert!((2_000..2_256).contains(&spent), "{spent}");
    assert_eq!(service.pending(), 199 - first.len());
    assert!(first.windows(2).all(|w| w[0].entity < w[1].entity));
    // A newcomer with the lowest ID does not overtake those that wait.
    let mut late = request(Mode::Walk, at(0, 1, 0), at(9, 1, 9));
    late.entity = EntityId(0);
    service.submit(late).expect("room");
    let second = service.run(&world, &pool, 1);
    assert!(second.iter().all(|o| o.entity != EntityId(0)));
    assert!(service.run(&world, &pool, 0).is_empty());
}

#[test]
fn a_repeated_request_costs_one_until_the_world_changes() {
    let mut world = walled(&[".......", "......."], 1);
    let pool = Pool::single();
    let wanted = request(Mode::Walk, at(0, 1, 0), at(6, 1, 0));
    let ask = |service: &mut PathService, world: &MapWorld| {
        service.submit(wanted.clone()).expect("room");
        service.run(world, &pool, 1_000).remove(0)
    };
    let mut service = PathService::new(8, 8);
    let first = ask(&mut service, &world);
    let again = ask(&mut service, &world);
    assert!(first.work > 1);
    assert_eq!(again.work, 1);
    assert_eq!(again.path, first.path);

    world.set(at(3, 1, 0), PathBlock::STONE);
    service.invalidate(at(3, 1, 0));
    let changed = ask(&mut service, &world);
    assert!(changed.work > 1);
    assert_ne!(changed.path, first.path);
}

#[test]
fn a_change_far_away_keeps_the_cache() {
    let world = walled(&[".......", "......."], 1);
    let pool = Pool::single();
    let wanted = request(Mode::Walk, at(0, 1, 0), at(6, 1, 0));
    let mut service = PathService::new(8, 8);
    service.submit(wanted.clone()).expect("room");
    service.run(&world, &pool, 1_000);
    service.invalidate(at(500, 1, 500));
    service.submit(wanted).expect("room");
    assert_eq!(service.run(&world, &pool, 1_000)[0].work, 1);
}

#[test]
fn the_queue_is_bounded_and_keeps_one_request_per_entity() {
    let world = walled(&["......."], 1);
    let mut service = PathService::new(1, 0);
    let mut first = request(Mode::Walk, at(0, 1, 0), at(6, 1, 0));
    service.submit(first.clone()).expect("room");
    first.targets = vec![at(2, 1, 0)];
    service.submit(first.clone()).expect("replaces");
    let mut other = first;
    other.entity = EntityId(2);
    assert!(service.submit(other.clone()).is_err());

    let done = service.run(&world, &Pool::single(), 1_000);
    let target = done[0].path.as_ref().expect("a path").target;
    assert_eq!((done.len(), target), (1, at(2, 1, 0)));

    service.submit(other).expect("room again");
    service.cancel(EntityId(2));
    assert!(service.run(&world, &Pool::single(), 1_000).is_empty());
}
