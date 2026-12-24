//! The spatial grid: its queries against a brute-force answer.

use orewyn::kernel::EntityId;
use orewyn::kernel::grid::SpatialGrid;
use proptest::prelude::*;

fn grid(points: &[[f64; 3]]) -> SpatialGrid {
    let mut grid = SpatialGrid::new();
    for (i, p) in points.iter().enumerate() {
        grid.set(EntityId(i as u64 + 1), *p);
    }
    grid
}

fn squared(a: [f64; 3], b: [f64; 3]) -> f64 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

fn ids(v: &[u64]) -> Vec<EntityId> {
    v.iter().map(|i| EntityId(*i)).collect()
}

#[test]
fn box_and_radius_include_their_bounds_in_id_order() {
    let g = grid(&[
        [16.0, 0.0, 0.0],
        [-0.5, 0.0, 0.0],
        [0.0, 0.0, 0.0],
        [17.0, 0.0, 0.0],
    ]);
    let mut out = ids(&[99]);
    g.within_box([-0.5, 0.0, 0.0], [16.0, 0.0, 0.0], &mut out);
    assert_eq!(out, ids(&[1, 2, 3]));
    g.within_radius([0.0, 0.0, 0.0], 16.0, &mut out);
    assert_eq!(out, ids(&[1, 2, 3]));
    g.within_radius([0.0, 0.0, 0.0], -1.0, &mut out);
    assert!(out.is_empty());
    g.within_box([1.0, 0.0, 0.0], [0.0, 0.0, 0.0], &mut out);
    assert!(out.is_empty());
}

#[test]
fn nearest_breaks_ties_by_id_filters_and_stops_at_the_radius() {
    let mut g = grid(&[[100.0, 0.0, 0.0], [-100.0, 0.0, 0.0], [0.0, 300.0, 0.0]]);
    let any = |_| true;
    assert_eq!(g.nearest([0.0; 3], 1000.0, any), Some(EntityId(1)));
    assert_eq!(g.nearest([0.0; 3], 100.0, any), Some(EntityId(1)));
    assert_eq!(g.nearest([0.0; 3], 99.9, any), None);
    assert_eq!(
        g.nearest([0.0; 3], f64::INFINITY, |id| id.0 == 3),
        Some(EntityId(3))
    );
    assert_eq!(g.nearest([0.0; 3], f64::NAN, any), None);
    // A closer one outside the first search cube must not lose to a corner.
    g.set(EntityId(4), [15.0, 15.0, 15.0]);
    g.set(EntityId(5), [20.0, 0.0, 0.0]);
    assert_eq!(g.nearest([0.0; 3], 1000.0, any), Some(EntityId(5)));
}

#[test]
fn moving_and_removing_keeps_every_entry() {
    let mut g = grid(&[[1.0, 1.0, 1.0], [2.0, 1.0, 1.0], [3.0, 1.0, 1.0]]);
    g.set(EntityId(1), [100.0, 1.0, 1.0]);
    assert!(g.remove(EntityId(2)));
    assert!(!g.remove(EntityId(2)));
    assert_eq!(g.len(), 2);
    assert_eq!(g.position(EntityId(3)), Some([3.0, 1.0, 1.0]));
    assert_eq!(g.position(EntityId(1)), Some([100.0, 1.0, 1.0]));
    g.set(EntityId(3), [f64::NAN, 0.0, 0.0]);
    assert_eq!(g.position(EntityId(3)), None);
    assert_eq!(g.len(), 1);
}

/// Positions from a few cells around the origin, with exact cell edges.
fn point() -> impl Strategy<Value = [f64; 3]> {
    let axis = || prop_oneof![-80.0..80.0, (-5i32..5).prop_map(|c| f64::from(c * 16))];
    [axis(), axis(), axis()]
}

proptest! {
    #[test]
    fn queries_match_brute_force_after_moves(
        start in prop::collection::vec(point(), 0..60),
        moves in prop::collection::vec((0usize..60, prop::option::of(point())), 0..60),
        center in point(),
        radius in 0.0..200.0,
    ) {
        let mut g = grid(&start);
        let mut truth: std::collections::BTreeMap<u64, [f64; 3]> =
            start.iter().enumerate().map(|(i, p)| (i as u64 + 1, *p)).collect();
        for (i, to) in moves {
            let id = i as u64 + 1;
            if let Some(p) = to {
                g.set(EntityId(id), p);
                truth.insert(id, p);
            } else {
                g.remove(EntityId(id));
                truth.remove(&id);
            }
        }
        let inside = |p: &[f64; 3]| squared(*p, center) <= radius * radius;
        let expect: Vec<EntityId> =
            truth.iter().filter(|(_, p)| inside(p)).map(|(i, _)| EntityId(*i)).collect();
        let mut out = Vec::new();
        g.within_radius(center, radius, &mut out);
        prop_assert_eq!(&out, &expect);
        let low = center.map(|v| v - radius);
        let high = center.map(|v| v + radius / 2.0);
        g.within_box(low, high, &mut out);
        let boxed: Vec<EntityId> = truth
            .iter()
            .filter(|(_, p)| (0..3).all(|i| p[i] >= low[i] && p[i] <= high[i]))
            .map(|(i, _)| EntityId(*i))
            .collect();
        prop_assert_eq!(out, boxed);
        let best = truth
            .iter()
            .filter(|(_, p)| inside(p))
            .min_by(|a, b| squared(*a.1, center).total_cmp(&squared(*b.1, center)))
            .map(|(i, _)| EntityId(*i));
        prop_assert_eq!(g.nearest(center, radius, |_| true), best);
    }
}
