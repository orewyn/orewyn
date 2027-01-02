//! Who sees which entity, and the table of vanilla's numbers.

use crate::tracking_common;

use orewyn_kernel::EntityId;
use orewyn_kernel::entity_tracking::{EntityKind, Report, Tracked, Tracker};
use tracking_common::{entity, watcher};

fn ids(v: &[u64]) -> Vec<EntityId> {
    v.iter().map(|i| EntityId(*i)).collect()
}

/// (appeared, viewers, disappeared) of one entity.
fn news(report: &Report, id: u64) -> (Vec<EntityId>, Vec<EntityId>, Vec<EntityId>) {
    report
        .entries()
        .iter()
        .find(|e| e.entity == EntityId(id))
        .map(|e| {
            (
                report.appeared(e).to_vec(),
                report.viewers(e).to_vec(),
                report.disappeared(e).to_vec(),
            )
        })
        .unwrap_or_default()
}

/// Whether a watcher at the origin sees one entity of `kind` at `position`.
fn seen(kind: &str, position: [f64; 3], view: u8, percent: u32) -> bool {
    let mut w = watcher(100, [0.0; 3]);
    w.view_distance = view;
    let mut tracker = Tracker::new(percent);
    !news(tracker.tick(&[entity(1, kind, position)], &[w]), 1)
        .0
        .is_empty()
}

#[test]
fn ranges_are_horizontal_and_inclusive_and_per_type() {
    // Items reach 6 chunks, 96 blocks; the height does not count.
    assert!(seen("item", [96.0, 500.0, 0.0], 10, 100));
    assert!(!seen("item", [96.01, 0.0, 0.0], 10, 100));
    assert!(!seen("item", [68.0, 0.0, 68.0], 10, 100));
    assert!(seen("zombie", [128.0, 0.0, 0.0], 10, 100));
    assert!(!seen("zombie", [128.01, 0.0, 0.0], 10, 100));
    // The view distance caps the range.
    assert!(seen("zombie", [32.0, 0.0, 0.0], 2, 100));
    assert!(!seen("zombie", [32.01, 0.0, 0.0], 2, 100));
    // The broadcast range percentage scales the type's range in whole blocks.
    assert!(seen("item", [48.0, 0.0, 0.0], 10, 50));
    assert!(!seen("item", [48.01, 0.0, 0.0], 10, 50));
    // A marker is never tracked.
    assert!(!seen("marker", [0.0; 3], 10, 100));
}

#[test]
fn a_vehicle_is_seen_as_far_as_its_passengers() {
    let mut boat = entity(1, "arrow", [100.0, 0.0, 0.0]);
    let watchers = [watcher(100, [0.0; 3])];
    let mut tracker = Tracker::default();
    assert!(tracker.tick(&[boat], &watchers).entries().is_empty());
    boat.passenger_range = 10;
    assert_eq!(news(tracker.tick(&[boat], &watchers), 1).0, ids(&[100]));
}

#[test]
fn walking_away_hides_and_coming_back_shows() {
    let items = [
        entity(1, "item", [0.0; 3]),
        entity(2, "item", [1.0, 0.0, 0.0]),
    ];
    let mut tracker = Tracker::default();
    let both = [watcher(100, [0.0; 3]), watcher(101, [10.0, 0.0, 0.0])];
    tracker.tick(&items, &both);
    // Watcher 100 walks away.
    let away = [watcher(100, [500.0, 0.0, 0.0]), both[1]];
    let report = tracker.tick(&items, &away);
    assert_eq!(news(report, 1).2, ids(&[100]));
    assert_eq!(news(report, 2).2, ids(&[100]));
    // It comes back, and entity 2 is removed.
    let report = tracker.tick(&items[..1], &both);
    assert_eq!(news(report, 1).0, ids(&[100]));
    assert_eq!(news(report, 2), (ids(&[]), ids(&[]), ids(&[101])));
    // Watcher 101 leaves the region: it loses what it saw.
    let report = tracker.tick(&items[..1], &both[..1]);
    assert_eq!(news(report, 1).2, ids(&[101]));
    assert!(tracker.sent(EntityId(2)).is_none());
}

#[test]
fn a_player_does_not_see_itself() {
    let players = [
        entity(1, "player", [0.0; 3]),
        entity(2, "player", [1.0, 0.0, 0.0]),
    ];
    let watchers = [watcher(1, [0.0; 3]), watcher(2, [1.0, 0.0, 0.0])];
    let mut tracker = Tracker::default();
    let report = tracker.tick(&players, &watchers);
    assert_eq!(news(report, 1).0, ids(&[2]));
    assert_eq!(news(report, 2).0, ids(&[1]));
}

#[test]
fn the_report_is_ordered_and_repeats() {
    let entities: Vec<Tracked> = (1..40u32)
        .map(|i| {
            entity(
                u64::from(i),
                "item",
                [f64::from(i * 37 % 29) * 7.0, 0.0, 0.0],
            )
        })
        .collect();
    let watchers = [watcher(100, [0.0; 3]), watcher(101, [100.0, 0.0, 0.0])];
    let run = || format!("{:?}", Tracker::default().tick(&entities, &watchers));
    assert_eq!(run(), run());
    let mut tracker = Tracker::default();
    let report = tracker.tick(&entities, &watchers);
    let order: Vec<EntityId> = report.entries().iter().map(|e| e.entity).collect();
    assert!(order.windows(2).all(|w| w[0] < w[1]));
    assert!(
        report
            .entries()
            .iter()
            .all(|e| report.viewers(e).is_sorted())
    );
}

#[test]
fn the_table_matches_the_entity_registry() {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1/reports/registries.json"
    );
    let text = std::fs::read_to_string(path).expect("run cargo xtask extract-data");
    let json: serde_json::Value = serde_json::from_str(&text).unwrap();
    let entries = json["minecraft:entity_type"]["entries"]
        .as_object()
        .unwrap();
    assert_eq!(entries.len(), EntityKind::all().count());
    for (kind, info) in EntityKind::all() {
        let entry = &entries[&format!("minecraft:{}", info.name)];
        assert_eq!(entry["protocol_id"], u64::from(kind.0), "{}", info.name);
    }
    for (name, numbers) in [
        ("item", (6, 20, true)),
        ("experience_orb", (6, 20, true)),
        ("player", (32, 2, false)),
        ("text_display", (10, 1, true)),
        ("item_frame", (10, 0, false)),
    ] {
        let info = EntityKind::by_name(name).unwrap().info().unwrap();
        assert_eq!(
            (info.range, info.interval, info.track_deltas),
            numbers,
            "{name}"
        );
    }
}

#[test]
fn many_watchers_anywhere_see_exactly_what_is_in_range() {
    // Spread over both signs and many squares of the watcher index.
    let at = |i: u32, k: u32| f64::from(i * k % 97) * 13.0 - 600.0;
    let entities: Vec<Tracked> = (1..400u32)
        .map(|i| entity(u64::from(i), "zombie", [at(i, 31), 0.0, at(i, 57)]))
        .collect();
    let watchers: Vec<_> = (0..30u32)
        .map(|i| watcher(1000 + u64::from(i), [at(i, 17), 0.0, at(i, 43)]))
        .collect();
    let mut tracker = Tracker::default();
    let report = tracker.tick(&entities, &watchers);
    let mut pairs = 0;
    for e in &entities {
        let expect: Vec<EntityId> = watchers
            .iter()
            .filter(|w| {
                let (dx, dz) = (w.position[0] - e.position[0], w.position[2] - e.position[2]);
                dx * dx + dz * dz <= 128.0 * 128.0
            })
            .map(|w| w.id)
            .collect();
        pairs += expect.len();
        assert_eq!(news(report, e.id.0).0, expect, "entity {}", e.id.0);
    }
    assert!(pairs > 100, "the case tests something: {pairs}");
}

/// What is kept for each watcher by its place is found for every viewer of the tick, also
/// after the watchers before it changed.
#[test]
fn each_viewer_has_its_place_among_the_watchers() {
    let items = [entity(1, "item", [0.0; 3])];
    let mut tracker = Tracker::default();
    // Watcher 100 is too far to see the item in the first tick, and gone in the second.
    let far = watcher(100, [500.0, 0.0, 0.0]);
    let near = [watcher(101, [0.0; 3]), watcher(102, [1.0, 0.0, 0.0])];
    for watchers in [vec![far, near[0], near[1]], near.to_vec()] {
        let report = tracker.tick(&items, &watchers);
        for entry in report.entries() {
            let placed = report.places(entry).iter();
            let placed: Vec<_> = placed.map(|&p| watchers[p as usize].id).collect();
            assert_eq!(placed, report.viewers(entry));
            assert_eq!(report.viewers(entry), ids(&[101, 102]));
        }
    }
}
