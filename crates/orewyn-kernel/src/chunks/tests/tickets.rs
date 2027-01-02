//! Tickets counted viewer by viewer give what the plan gives for all viewers at once.

mod retarget;

use std::collections::BTreeMap;

use orewyn_shared::world::{ChunkPos, Status};
use proptest::prelude::*;

use super::super::{Providers, WorldChunks, plan};
use super::mock::{Dark, Test};
use super::{Arc, Pool, settings, world};

fn generated() -> WorldChunks {
    world(
        Providers {
            spawning: None,
            mobs: None,
            generator: Some(Arc::new(Test { calls: 0.into() })),
            storage: None,
            lighting: Some(Arc::new(Dark)),
            blocks: Vec::new(),
            physics: None,
        },
        settings(),
    )
}

fn wanted(w: &WorldChunks) -> BTreeMap<ChunkPos, Status> {
    w.entries
        .iter()
        .filter_map(|(p, e)| Some((*p, e.wants.status()?)))
        .collect()
}

fn required(w: &WorldChunks, viewers: &[ChunkPos]) -> BTreeMap<ChunkPos, Status> {
    let view = i32::try_from(w.view_distance()).unwrap();
    let ticketed = viewers.iter().flat_map(|v| {
        (-view..=view).flat_map(move |dz| {
            (-view..=view).map(move |dx| ChunkPos {
                x: v.x + dx,
                z: v.z + dz,
            })
        })
    });
    plan::required(&w.pipeline, ticketed)
}

fn viewers() -> impl Strategy<Value = Vec<ChunkPos>> {
    proptest::collection::vec((-6i32..6, -6i32..6), 0..5)
        .prop_map(|v| v.into_iter().map(|(x, z)| ChunkPos { x, z }).collect())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]
    /// However the viewers move, each chunk is wanted at the status that the plan gives, and the
    /// chunks with work to do are the ones below it.
    #[test]
    fn counted_tickets_match_the_plan(moves in proptest::collection::vec(viewers(), 1..8)) {
        let mut w = generated();
        for at in moves {
            w.set_viewers(&at, BTreeMap::new());
            let want = required(&w, &at);
            prop_assert_eq!(wanted(&w), want.clone());
            w.load(&Pool::single());
            let behind: Vec<ChunkPos> = want
                .into_iter()
                .filter(|(p, s)| w.get(*p).is_some_and(|c| c.status < *s))
                .map(|(p, _)| p)
                .collect();
            let mut queued: Vec<ChunkPos> = w.behind.iter().map(|(_, p)| *p).collect();
            queued.sort();
            prop_assert_eq!(queued, behind);
            let each: Vec<_> = at.iter().map(|v| (*v, required(&w, &[*v]))).collect();
            for (near, p) in &w.behind {
                let least = each
                    .iter()
                    .filter(|(_, need)| need.contains_key(p))
                    .map(|(v, _)| u64::from(v.x.abs_diff(p.x)).pow(2) + u64::from(v.z.abs_diff(p.z)).pow(2))
                    .min();
                prop_assert!(Some(*near) <= least, "queued no later than its nearest viewer asks");
            }
        }
    }
}

#[test]
fn a_settled_world_has_no_work_left() {
    let mut w = generated();
    let at = [ChunkPos { x: 0, z: 0 }];
    let mut ready = 0;
    for _ in 0..12 {
        ready += w.tick(&Pool::single(), &at).ready.len();
    }
    assert_eq!(ready, 9, "each chunk of the view is reported once");
    assert!(w.behind.is_empty() && w.unloaded.is_empty());
}
