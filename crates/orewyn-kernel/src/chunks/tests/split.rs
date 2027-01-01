//! Splitting worlds does not depend on what they have loaded: each moves as one value.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::Chunk;

use super::*;
use crate::kernel::split::{Part, Split};

/// Eight worlds, each with the chunks that a view distance of `view` loads.
fn worlds(view: u32) -> BTreeMap<String, WorldChunks> {
    let (generator, mem) = (
        Arc::new(Test { calls: 0.into() }),
        Arc::new(Memory::default()),
    );
    let pool = Pool::single();
    (0..8)
        .map(|n| {
            let mut s = settings();
            s.view_distance = view;
            let mut w = world(providers(&generator, &mem), s);
            run(&mut w, &pool, &origin(), 12);
            (format!("orewyn:{n}"), w)
        })
        .collect()
}

/// Where each loaded chunk of the square around the origin lies, and how many hold it.
fn places(worlds: &BTreeMap<String, WorldChunks>, view: i32) -> Vec<(*const Chunk, usize)> {
    let square = (-view..=view).flat_map(|z| (-view..=view).map(move |x| ChunkPos { x, z }));
    let held = |chunk: Arc<Chunk>| (Arc::as_ptr(&chunk), Arc::strong_count(&chunk));
    worlds
        .values()
        .flat_map(|w| square.clone().filter_map(|at| w.full(at)))
        .map(held)
        .collect()
}

#[test]
fn a_split_of_eight_worlds_touches_none_of_their_chunks() {
    // 9 and 1,089 chunks in each world: a split moves eight values either way.
    for view in [1_u8, 16] {
        let mut whole = worlds(u32::from(view));
        let before = places(&whole, i32::from(view));
        let side = 2 * usize::from(view) + 1;
        assert_eq!(before.len(), 8 * side * side);
        let mut parts = Vec::new();
        while let Some(name) = whole.keys().next().cloned() {
            let part = Part::new(BTreeSet::from([name]), &BTreeMap::new(), 0, 8);
            parts.push(whole.split(&part));
        }
        assert!(whole.is_empty());
        for part in parts {
            whole.join(part);
        }
        assert_eq!(places(&whole, i32::from(view)), before);
    }
}
