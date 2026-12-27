//! The order of the writing steps, and what does not change it.

use super::writes::{Spill, overlaps, spilling, whole};
use super::{Arc, Pool, origin, run};
use orewyn_shared::world::ChunkPos;

/// The chunks of a run of columns, `x` to `x + 3`.
fn columns(x: i32) -> Vec<ChunkPos> {
    (x..x + 4)
        .flat_map(|x| (0..8).map(move |z| ChunkPos { x, z }))
        .collect()
}

/// The blocks follow from what was asked for in which order, not from how far the chunks of the
/// request before are, or whether they have left memory.
#[test]
fn the_time_between_two_requests_does_not_change_the_order() {
    let made = |between: usize| {
        let generator = Arc::new(Spill::default());
        let mut w = spilling(&generator, &Arc::default(), 0, false);
        let pool = Pool::single();
        w.request(&columns(0));
        run(&mut w, &pool, &[], between);
        if between > 40 {
            for pos in columns(0) {
                w.withdraw(pos);
            }
            run(&mut w, &pool, &[], 20);
            assert!(w.get(ChunkPos { x: 0, z: 0 }).is_none(), "it left memory");
        }
        w.request(&columns(4));
        run(&mut w, &pool, &[], 60);
        for pos in columns(4) {
            whole(&w, pos);
        }
        overlaps(&generator)
    };
    let at_once = made(0);
    assert_eq!(at_once, made(3));
    assert_eq!(at_once, made(60));
}

#[test]
fn tiles_that_do_not_overlap_run_in_the_same_tick() {
    let generator = Arc::new(Spill::default());
    let mut w = spilling(&generator, &Arc::default(), 0, true);
    let wanted: Vec<ChunkPos> = (0..14)
        .flat_map(|x| (0..14).map(move |z| ChunkPos { x, z }))
        .collect();
    w.request(&wanted);
    // Terrain, the four turns, and the last step with its light.
    run(&mut w, &Pool::single(), &[], 8);
    for pos in wanted {
        whole(&w, pos);
    }
    assert_eq!(generator.tiles.lock().unwrap().len(), 64);
}

#[test]
fn a_chunk_whose_step_fails_does_not_undo_the_rest_of_its_tile() {
    let bad = ChunkPos { x: 0, z: 0 };
    let generator = Arc::new(Spill {
        bad: Some(bad),
        ..Spill::default()
    });
    let mut w = spilling(&generator, &Arc::default(), 0, true);
    run(&mut w, &Pool::single(), &origin(), 40);
    // Those before it in its tile have taken the step, and it holds back those after it.
    let writers = generator.writers.lock().unwrap();
    let before = [(-1, -1), (-1, 0), (0, -1)].map(|(x, z)| ChunkPos { x, z });
    assert!(before.iter().all(|pos| writers.contains(pos)));
    assert_eq!(w.held_up(bad).then_some(bad), Some(bad));
    assert_eq!(w.failing().map(|(_, chunks)| chunks), None, "no plugin");
}
