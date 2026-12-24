//! The region map: merge, split, keys and their invariants.

use std::collections::BTreeSet;

use orewyn::kernel::region::{Change, Settings, WorldMap};
use orewyn::model::{RegionKey, Section};
use proptest::prelude::*;

fn s(x: i32, z: i32) -> Section {
    Section { x, z }
}

fn set(v: &[(i32, i32)]) -> BTreeSet<Section> {
    v.iter().map(|(x, z)| s(*x, *z)).collect()
}

const CFG: Settings = Settings {
    buffer: 1,
    split_delay: 3,
};

#[test]
fn two_far_players_have_two_regions_and_near_players_one() {
    let mut map = WorldMap::new();
    let far = set(&[(0, 0), (10, 10)]);
    let changes = map.update(1, &far, &CFG);
    assert_eq!(
        changes,
        vec![Change::Opened(RegionKey(1)), Change::Opened(RegionKey(2))]
    );
    assert_ne!(map.region_of(s(0, 0)), map.region_of(s(10, 10)));
    // The second player moves to the next section of the first.
    let near = set(&[(0, 0), (1, 1)]);
    let changes = map.update(2, &near, &CFG);
    assert_eq!(map.region_of(s(0, 0)), Some(RegionKey(1)), "{changes:?}");
    assert_eq!(map.region_of(s(0, 0)), map.region_of(s(1, 1)));
    assert!(
        changes.contains(&Change::Closed(RegionKey(2)))
            || changes.iter().any(|c| matches!(c, Change::Merged { .. }))
    );
}

#[test]
fn a_merge_keeps_the_lowest_key() {
    let mut map = WorldMap::new();
    map.update(1, &set(&[(5, 5), (0, 0)]), &CFG);
    // (0,0) is the lowest section, so it got key 1; (5,5) got key 2.
    assert_eq!(map.region_of(s(0, 0)), Some(RegionKey(1)));
    assert_eq!(map.region_of(s(5, 5)), Some(RegionKey(2)));
    let both = set(&[(0, 0), (1, 1), (2, 2), (3, 3), (4, 4), (5, 5)]);
    let changes = map.update(2, &both, &CFG);
    assert_eq!(
        changes,
        vec![Change::Merged {
            into: RegionKey(1),
            from: vec![RegionKey(2)]
        }]
    );
    assert_eq!(map.regions().len(), 1);
}

#[test]
fn a_gap_splits_only_after_the_delay_and_the_lowest_group_keeps_the_key() {
    let mut map = WorldMap::new();
    map.update(1, &set(&[(0, 0), (1, 0), (2, 0)]), &CFG);
    let apart = set(&[(0, 0), (2, 0)]);
    // Gap starts at tick 2; the delay is 3 ticks, so tick 5 splits.
    for t in 2..5 {
        assert_eq!(map.update(t, &apart, &CFG), vec![], "tick {t}");
        assert_eq!(map.regions().len(), 1);
    }
    let changes = map.update(5, &apart, &CFG);
    assert_eq!(
        changes,
        vec![Change::Split {
            from: RegionKey(1),
            into: vec![(RegionKey(2), vec![s(2, 0)])]
        }]
    );
    assert_eq!(map.region_of(s(0, 0)), Some(RegionKey(1)));
    assert_eq!(map.region_of(s(2, 0)), Some(RegionKey(2)));
}

#[test]
fn a_gap_that_closes_in_time_resets_the_timer() {
    let mut map = WorldMap::new();
    map.update(1, &set(&[(0, 0), (1, 0), (2, 0)]), &CFG);
    let apart = set(&[(0, 0), (2, 0)]);
    let joined = set(&[(0, 0), (1, 0), (2, 0)]);
    for round in 0..10u64 {
        let t = 2 + round * 3;
        assert_eq!(map.update(t, &apart, &CFG), vec![]);
        assert_eq!(map.update(t + 1, &apart, &CFG), vec![]);
        assert_eq!(map.update(t + 2, &joined, &CFG), vec![]);
    }
    assert_eq!(map.regions().len(), 1);
}

#[test]
fn a_player_on_the_buffer_edge_causes_no_split() {
    let mut map = WorldMap::new();
    let cfg = Settings {
        buffer: 1,
        split_delay: 600,
    };
    for t in 1..400u64 {
        // One player stays; the other steps over the edge every tick.
        let other = if t % 2 == 0 { (1, 0) } else { (2, 0) };
        let changes = map.update(t, &set(&[(0, 0), other]), &cfg);
        assert!(
            !changes.iter().any(|c| matches!(c, Change::Split { .. })),
            "tick {t}: {changes:?}"
        );
    }
}

#[test]
fn a_region_with_no_active_section_closes() {
    let mut map = WorldMap::new();
    map.update(1, &set(&[(0, 0)]), &CFG);
    assert_eq!(
        map.update(2, &set(&[]), &CFG),
        vec![Change::Closed(RegionKey(1))]
    );
    assert!(map.is_empty());
    // A later region takes a new key; keys are never reused.
    map.update(3, &set(&[(0, 0)]), &CFG);
    assert_eq!(map.region_of(s(0, 0)), Some(RegionKey(2)));
}

fn walk() -> impl Strategy<Value = Vec<BTreeSet<Section>>> {
    let grid = prop::collection::btree_set((-4i32..5, -4i32..5), 0..14)
        .prop_map(|v| v.into_iter().map(|(x, z)| Section { x, z }).collect());
    prop::collection::vec(grid, 1..40)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// After every update no two active sections within the buffer are in
    /// different regions, every active section has a region, and an
    /// inactive one has none.
    #[test]
    fn no_two_near_sections_are_in_different_regions(
        ticks in walk(), buffer in 1u32..4, delay in 0u64..6,
    ) {
        let cfg = Settings { buffer, split_delay: delay };
        let mut map = WorldMap::new();
        for (i, active) in ticks.iter().enumerate() {
            map.update(i as u64 + 1, active, &cfg);
            for a in active {
                prop_assert!(map.region_of(*a).is_some());
                for b in active {
                    if a.distance(*b) <= buffer {
                        prop_assert_eq!(map.region_of(*a), map.region_of(*b));
                    }
                }
            }
            let owned: usize = map.regions().values().map(|r| r.sections.len()).sum();
            prop_assert_eq!(owned, active.len());
        }
    }

    /// A region splits only after its gap lasted the delay, and a gap that
    /// has lasted the delay is gone by the end of the tick.
    #[test]
    fn no_region_splits_before_its_gap_lasted(
        ticks in walk(), buffer in 1u32..3, delay in 1u64..6,
    ) {
        let cfg = Settings { buffer, split_delay: delay };
        let mut map = WorldMap::new();
        for (i, active) in ticks.iter().enumerate() {
            let tick = i as u64 + 1;
            let before = map.clone();
            let changes = map.update(tick, active, &cfg);
            for c in &changes {
                if let Change::Split { from, .. } = c {
                    // The region that split, or the regions merged into it, had a gap.
                    let since = before
                        .regions()
                        .values()
                        .filter_map(|r| r.gap_since)
                        .min();
                    let _ = from;
                    prop_assert!(since.is_some_and(|s| tick - s >= delay), "{c:?} at {tick}");
                }
            }
            for r in map.regions().values() {
                if let Some(since) = r.gap_since {
                    prop_assert!(tick - since < delay);
                }
            }
        }
    }

    /// A merge keeps the lowest key.
    #[test]
    fn a_merge_keeps_the_lowest_key_always(ticks in walk(), delay in 0u64..6) {
        let cfg = Settings { buffer: 1, split_delay: delay };
        let mut map = WorldMap::new();
        for (i, active) in ticks.iter().enumerate() {
            for c in map.update(i as u64 + 1, active, &cfg) {
                if let Change::Merged { into, from } = c {
                    prop_assert!(from.iter().all(|k| into < *k));
                }
            }
        }
    }

    /// The same inputs always give the same keys.
    #[test]
    fn keys_depend_on_the_inputs_only(ticks in walk(), delay in 0u64..6) {
        let cfg = Settings { buffer: 1, split_delay: delay };
        let (mut a, mut b) = (WorldMap::new(), WorldMap::new());
        for (i, active) in ticks.iter().enumerate() {
            let t = i as u64 + 1;
            prop_assert_eq!(a.update(t, active, &cfg), b.update(t, active, &cfg));
        }
        prop_assert_eq!(a.regions(), b.regions());
    }
}

#[test]
fn a_group_one_step_from_a_region_stays_in_it_and_a_jump_opens_a_new_one() {
    let mut map = WorldMap::new();
    map.update(1, &set(&[(0, 0), (5, 0)]), &CFG);
    // The second player steps from (5,0) to (4,0): still region 2.
    map.update(2, &set(&[(0, 0), (4, 0)]), &CFG);
    assert_eq!(map.region_of(s(4, 0)), Some(RegionKey(2)));
    // A third group jumps to (20,0), far from any old section: a new region, key 3.
    map.update(3, &set(&[(0, 0), (4, 0), (20, 0)]), &CFG);
    assert_eq!(map.region_of(s(20, 0)), Some(RegionKey(3)));
    assert_eq!(map.region_of(s(4, 0)), Some(RegionKey(2)));
}

proptest! {
    /// A section that moves one step in one tick keeps its key, or merges
    /// into a lower one; it never gets a fresh key.
    #[test]
    fn a_single_step_never_opens_a_region(
        x in -20i32..20, z in -20i32..20, dx in -1i32..=1, dz in -1i32..=1,
    ) {
        let mut map = WorldMap::new();
        map.update(1, &set(&[(x, z)]), &CFG);
        let key = map.region_of(s(x, z)).unwrap();
        map.update(2, &set(&[(x + dx, z + dz)]), &CFG);
        prop_assert_eq!(map.region_of(s(x + dx, z + dz)), Some(key));
    }
}
