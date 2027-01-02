//! A viewer that moves changes only the edges of its view, and ends with the tickets of one that
//! left its view and took the new one whole.

use std::collections::BTreeMap;

use orewyn_shared::world::{ChunkPos, Status};
use proptest::prelude::*;

use super::super::super::entry::Entry;
use super::super::super::shape::{Shape, Wants};
use super::super::super::{Providers, Settings, WorldChunks};
use super::super::mock::Dark;
use super::super::{Arc, settings, world};

const VIEW: u32 = 3;

fn made(beside_ticks: bool) -> WorldChunks {
    let providers = Providers {
        generator: Some(Arc::new(super::super::writes::Spill::default())),
        lighting: Some(Arc::new(Dark)),
        ..Providers::default()
    };
    let settings = Settings {
        beside_ticks,
        view_distance: VIEW,
        ..settings()
    };
    world(providers, settings)
}

/// A viewer: where it stands, and a view distance of its own.
type Viewer = ((i32, i32), Option<u32>);

/// What one viewer does in one step of a walk.
#[derive(Debug, Clone)]
enum Act {
    Walk(i32, i32),
    Jump(i32, i32),
    Join((i32, i32), Option<u32>),
    Leave,
    Radius(Option<u32>),
}

fn acts() -> impl Strategy<Value = Vec<(usize, Act)>> {
    let place = || (-12i32..12, -12i32..12);
    let radius = || proptest::option::of(1u32..6);
    let act = prop_oneof![
        6 => (-2i32..=2, -2i32..=2).prop_map(|(x, z)| Act::Walk(x, z)),
        1 => place().prop_map(|(x, z)| Act::Jump(x, z)),
        2 => (place(), radius()).prop_map(|(at, r)| Act::Join(at, r)),
        1 => Just(Act::Leave),
        1 => radius().prop_map(Act::Radius),
    ];
    proptest::collection::vec((0usize..4, act), 1..4)
}

fn apply(viewers: &mut Vec<Viewer>, who: usize, act: &Act) {
    if let &Act::Join(at, radius) = act {
        viewers.push((at, radius));
        viewers.truncate(4);
        return;
    }
    let Some(i) = who.checked_rem(viewers.len()) else {
        return;
    };
    match *act {
        Act::Walk(x, z) => viewers[i].0 = (viewers[i].0.0 + x, viewers[i].0.1 + z),
        Act::Jump(x, z) => viewers[i].0 = (x, z),
        Act::Radius(radius) => viewers[i].1 = radius,
        Act::Leave => drop(viewers.remove(i)),
        Act::Join(..) => {}
    }
}

fn split(viewers: &[Viewer]) -> (Vec<ChunkPos>, BTreeMap<ChunkPos, u32>) {
    let at = |(x, z)| ChunkPos { x, z };
    let all = viewers.iter().map(|v| at(v.0)).collect();
    let radii = viewers.iter().filter_map(|v| Some((at(v.0), v.1?)));
    (all, radii.filter(|(_, r)| *r != VIEW).collect())
}

/// What `set_viewers` did before it moved views: every new view whole, then every old one.
fn set_whole(w: &mut WorldChunks, viewers: &[ChunkPos], radii: BTreeMap<ChunkPos, u32>) {
    let mut now = viewers.to_vec();
    now.sort_unstable();
    now.dedup();
    let before: Vec<(ChunkPos, u32)> = (w.viewers.iter()).map(|&v| (v, w.radius_at(v))).collect();
    w.viewers = now.clone();
    w.radii.other = radii;
    let after: Vec<(ChunkPos, u32)> = now.iter().map(|&v| (v, w.radius_at(v))).collect();
    for &(v, r) in after.iter().filter(|v| !before.contains(v)) {
        let shape = w.shape_of(r);
        w.retarget(&[(v, Shape::clone(&shape))], &[], false);
    }
    for &(v, r) in before.iter().filter(|v| !after.contains(v)) {
        let shape = w.shape_of(r);
        w.retarget(&[], &[(v, Shape::clone(&shape))], false);
    }
}

/// The counts of every chunk, made from nothing.
fn counted(w: &mut WorldChunks) -> BTreeMap<ChunkPos, Wants> {
    let mut all: BTreeMap<ChunkPos, Wants> = BTreeMap::new();
    for v in w.viewers.clone() {
        let shape = w.shape_of(w.radius_at(v));
        for pos in shape.chunks(v) {
            let status = shape.status_at(v, pos).unwrap();
            all.entry(pos).or_default().change(status, true);
        }
    }
    let generated = w.pipeline.generated();
    for (to, radius) in w.targets() {
        let shape = w.shape_of(radius).capped(generated);
        for pos in shape.chunks(to) {
            let status = shape.status_at(to, pos).unwrap();
            all.entry(pos).or_default().change_ahead(status, true);
        }
    }
    all
}

fn counts(w: &WorldChunks) -> BTreeMap<ChunkPos, Wants> {
    let held = w.entries.iter().filter(|(_, e)| e.wants.status().is_some());
    held.map(|(p, e)| (*p, e.wants.clone())).collect()
}

/// Takes some wanted chunks to the status that they are wanted at, so that they wait for nothing.
fn make(w: &mut WorldChunks, every: usize) {
    let wanted = |e: &Entry| e.wants.status();
    let mut all: Vec<(ChunkPos, Status)> = (w.entries.iter())
        .filter_map(|(p, e)| Some((*p, wanted(e)?)))
        .collect();
    all.sort_unstable_by_key(|(p, _)| *p);
    for (pos, status) in all.into_iter().step_by(every) {
        let mut chunk = w.ungenerated(pos);
        chunk.status = status;
        w.entries.get_mut(&pos).unwrap().chunk = Some(Arc::new(chunk));
        w.requeue(pos);
    }
}

/// All that the tickets decide about each chunk.
fn tickets(w: &WorldChunks) -> impl PartialEq + std::fmt::Debug {
    let chunks: BTreeMap<ChunkPos, _> = (w.entries.iter())
        .map(|(p, e)| (*p, (e.wants.clone(), e.place, e.queued, e.leaves_at)))
        .collect();
    let mut unloaded = w.unloaded.clone();
    unloaded.sort_unstable();
    (chunks, unloaded, w.behind.clone(), w.leaving.clone())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]
    #[test]
    fn a_walk_gives_the_tickets_of_whole_views(
        walk in proptest::collection::vec((acts(), 1usize..5), 1..24),
    ) {
        let (mut moved, mut whole) = (made(false), made(false));
        let mut viewers: Vec<Viewer> = Vec::new();
        for (acts, every) in walk {
            for (who, act) in acts {
                apply(&mut viewers, who, &act);
            }
            let (at, radii) = split(&viewers);
            moved.set_viewers(&at, radii.clone());
            set_whole(&mut whole, &at, radii);
            prop_assert_eq!(tickets(&moved), tickets(&whole));
            prop_assert_eq!(counts(&moved), counted(&mut moved));
            // With one request for each whole view, as for each moved one.
            prop_assert_eq!(moved.kept.requests, whole.kept.requests);
            make(&mut moved, every);
            make(&mut whole, every);
        }
    }

    #[test]
    fn a_walk_that_looks_ahead_counts_what_is_made_from_nothing(
        walk in proptest::collection::vec((acts(), 1usize..5, 1u32..6), 1..24),
    ) {
        let mut w = made(true);
        let mut viewers: Vec<Viewer> = Vec::new();
        for (acts, every, view) in walk {
            for (who, act) in acts {
                apply(&mut viewers, who, &act);
            }
            let (at, radii) = split(&viewers);
            w.set_viewers(&at, radii);
            prop_assert_eq!(counts(&w), counted(&mut w));
            // The instance's distance changes now and then.
            if view < 3 {
                w.set_view_distance(view + 1);
                prop_assert_eq!(counts(&w), counted(&mut w));
                w.set_view_distance(VIEW);
            }
            make(&mut w, every);
        }
        w.set_viewers(&[], BTreeMap::new());
        prop_assert!(counts(&w).is_empty());
    }
}
