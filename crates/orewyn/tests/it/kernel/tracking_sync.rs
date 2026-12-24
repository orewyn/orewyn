//! What the update of an entity holds, tick by tick, as vanilla decides it.

#![allow(clippy::unwrap_used, reason = "a test fails by panicking")]
#![allow(
    clippy::float_cmp,
    clippy::unnecessary_wraps,
    reason = "positions are copied exactly, and movements compare as options"
)]

use crate::kernel::tracking_common;

use orewyn::kernel::entity_tracking::{Flags, Movement, Tracked, Tracker, Update, pack_degrees};
use tracking_common::{entity, watcher};

/// A tracker that one watcher looks through.
struct One(Tracker);

impl One {
    fn tick(&mut self, e: Tracked) -> Option<Update> {
        let report = self.0.tick(&[e], &[watcher(100, [0.0; 3])]);
        report.entries().first().and_then(|entry| entry.update)
    }

    /// Ticks until there is an update and says on which tick, counted from 1.
    fn next(&mut self, e: Tracked) -> (u32, Update) {
        (1..=1000)
            .find_map(|n| self.tick(e).map(|u| (n, u)))
            .unwrap()
    }
}

fn delta(d: [i16; 3]) -> Option<Movement> {
    Some(Movement::Delta {
        delta: d,
        rotation: None,
        on_ground: true,
    })
}

#[test]
fn an_item_updates_every_20_ticks_from_its_last_sent_position() {
    let mut t = One(Tracker::default());
    let mut item = entity(1, "item", [0.0; 3]);
    // The first tick sends a move of nothing, as vanilla does.
    assert_eq!(t.tick(item).unwrap().movement, delta([0; 3]));
    item.position = [1.5, 0.0, 0.0];
    let (ticks, update) = t.next(item);
    assert_eq!((ticks, update.movement), (20, delta([6144, 0, 0])));
    // Unchanged: silent until the forced position at tick 60.
    let (ticks, update) = t.next(item);
    assert_eq!((ticks, update.movement), (40, delta([0; 3])));
}

#[test]
fn a_display_updates_every_tick_and_a_frame_only_when_asked() {
    let mut t = One(Tracker::default());
    let mut display = entity(1, "block_display", [0.0; 3]);
    t.tick(display);
    display.position = [0.25, 0.0, 0.0];
    assert_eq!(t.tick(display).unwrap().movement, delta([1024, 0, 0]));

    let mut t = One(Tracker::default());
    let mut frame = entity(2, "item_frame", [0.0; 3]);
    assert_eq!(t.tick(frame), None);
    frame.position = [1.0, 0.0, 0.0];
    assert!((0..200).all(|_| t.tick(frame).is_none()));
    frame.flags = Flags::ON_GROUND | Flags::METADATA;
    let update = t.tick(frame).unwrap();
    assert!(update.metadata);
    assert_eq!(update.movement, delta([4096, 0, 0]));
}

#[test]
fn long_moves_ground_changes_and_age_send_the_full_state() {
    let full = |u: Update| matches!(u.movement, Some(Movement::Sync { .. }));
    let now = Flags::ON_GROUND | Flags::NEEDS_SYNC;
    let mut t = One(Tracker::default());
    let mut e = entity(1, "zombie", [0.0; 3]);
    e.flags = now;
    t.tick(e);
    e.position = [7.999, 0.0, 0.0];
    assert!(!full(t.tick(e).unwrap()));
    e.position = [16.0, 0.0, 0.0];
    assert!(full(t.tick(e).unwrap()), "8 blocks do not fit a delta");
    e.flags = Flags::NEEDS_SYNC;
    assert!(full(t.tick(e).unwrap()), "left the ground");
    // The 401st evaluation after a full one is full again.
    let mut t = One(Tracker::default());
    e.flags = now;
    let count = (0..1000).find(|_| t.tick(e).is_some_and(full)).unwrap();
    assert_eq!(count, 400);
}

#[test]
fn rotation_head_and_velocity_go_out_when_they_change() {
    let mut t = One(Tracker::default());
    let mut e = entity(1, "zombie", [0.0; 3]);
    t.tick(e);
    e.yaw = 90.0;
    e.head_yaw = -90.0;
    e.velocity = [0.0, 0.1, 0.0];
    let (ticks, update) = t.next(e);
    assert_eq!(ticks, 3, "zombies update every 3 ticks");
    assert_eq!(update.velocity, Some([0.0, 0.1, 0.0]));
    assert_eq!(update.head_yaw, Some(192));
    let rotate = Movement::Rotate {
        rotation: [64, 0],
        on_ground: true,
    };
    assert_eq!(update.movement, Some(rotate));
    // A velocity that stops is told, however small the change was.
    e.velocity = [1.0e-4, 0.0, 0.0];
    assert!(t.next(e).1.velocity.is_some());
    e.velocity = [0.0; 3];
    assert_eq!(t.next(e).1.velocity, Some([0.0; 3]));
    // A push goes out at once, off the interval.
    e.flags = Flags::ON_GROUND | Flags::SYNC_VELOCITY;
    assert!(t.tick(e).unwrap().velocity.is_some());
    assert_eq!(pack_degrees(-1.0), 255);
}

#[test]
fn a_passenger_sends_rotation_only_and_is_full_after_leaving() {
    let mut t = One(Tracker::default());
    let mut e = entity(1, "zombie", [0.0; 3]);
    t.tick(e);
    e.flags = Flags::ON_GROUND | Flags::RIDING | Flags::NEEDS_SYNC;
    e.position = [3.0, 0.0, 0.0];
    assert_eq!(t.tick(e), None);
    e.flags = Flags::ON_GROUND | Flags::NEEDS_SYNC;
    assert!(matches!(
        t.tick(e).unwrap().movement,
        Some(Movement::Sync { .. })
    ));
}

#[test]
fn a_teleport_jumps_to_the_next_interval() {
    let mut t = One(Tracker::default());
    let mut e = entity(1, "item", [0.0; 3]);
    t.tick(e);
    e.position = [2.0, 0.0, 0.0];
    e.flags = Flags::ON_GROUND | Flags::SYNC_POSITION;
    assert_eq!(t.tick(e).unwrap().movement, delta([8192, 0, 0]));
}

#[test]
fn a_blocked_item_off_the_grid_of_units_is_sent_in_full() {
    for (flags, full) in [(Flags::ON_GROUND, false), (Flags::HIT_VERTICAL, true)] {
        let mut t = One(Tracker::default());
        let mut item = entity(1, "item", [0.0; 3]);
        item.flags = flags;
        t.tick(item);
        item.position = [1.000_01, 0.0, 0.0];
        let update = t.next(item).1;
        assert_eq!(matches!(update.movement, Some(Movement::Sync { .. })), full);
    }
}

#[test]
fn a_late_watcher_spawns_at_the_state_that_its_update_starts_from() {
    let mut tracker = Tracker::default();
    let mut e = entity(1, "item", [0.0; 3]);
    let first = [watcher(100, [0.0; 3])];
    let second = [first[0], watcher(101, [0.0; 3])];
    tracker.tick(&[e], &first);
    e.position = [1.0, 0.0, 0.0];
    for _ in 0..19 {
        tracker.tick(&[e], &first);
    }
    let report = tracker.tick(&[e], &second);
    let entry = &report.entries()[0];
    assert_eq!(entry.spawn.unwrap().position, [0.0; 3]);
    assert_eq!(entry.update.unwrap().movement, delta([4096, 0, 0]));
    assert_eq!(report.viewers(entry).len(), 2);
    assert_eq!(tracker.sent(e.id).unwrap().position, [1.0, 0.0, 0.0]);
}
