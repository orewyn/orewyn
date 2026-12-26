//! The same inputs give the same outputs on 1, 2, 4 and 8 workers.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::kernel::common;
use crate::kernel::fixtures;

use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};

use common::{manifest, parts_full, request};
use fixtures::native;
use orewyn::kernel::replay::Stepper;
use orewyn::kernel::{EventSettings, PluginSlot, TickOutput};
use orewyn::model::{Acted, ClientAction, Input, Movement, PlayerProfile, WorldSet};
use uuid::Uuid;

type Log = Arc<Mutex<Vec<String>>>;

/// A plugin that logs what it gets.
fn logger(log: &Log) -> PluginSlot {
    let m = manifest(
        "t:rd",
        "[permissions]\nrequest = [\"host:players/read\"]\n[queries.players]\nread = [\"host:player/profile\"]\n",
    );
    let log = Arc::clone(log);
    let handler = native(Arc::new(AtomicU32::new(0)), move |i| {
        let rows: u32 = i.queries.iter().map(|q| q.rows).sum();
        log.lock()
            .unwrap()
            .push(format!("tick {:04} rows {rows}", i.tick));
        Ok(TickOutput::default())
    });
    PluginSlot::new(m, Box::new(handler))
}

fn who(n: usize) -> Uuid {
    Uuid::from_u128(u128::try_from(n).unwrap() + 1)
}

/// 24 players on a grid 600 blocks apart who then walk toward the origin;
/// returns what the plugin saw and the digest of each tick.
fn scenario(workers: usize) -> (Vec<String>, Vec<u64>, Vec<Vec<String>>) {
    let log: Log = Arc::default();
    let (mut parts, link) = parts_full(
        vec![logger(&log)],
        WorldSet::default(),
        3,
        EventSettings::default(),
    );
    parts.config.workers = workers;
    parts.config.split_delay = 4;
    let mut stepper = Stepper::new(parts, true);
    let mut held = Vec::new();
    for n in 0..24 {
        held.push(link.feed(Input::Joined {
            profile: PlayerProfile {
                uuid: who(n),
                name: format!("p{n}"),
            },
            connection: request().connection,
            saved: None,
        }));
    }
    let (mut digests, mut outputs) = (Vec::new(), Vec::new());
    for tick in 0..60u32 {
        for n in 0..24usize {
            let col = f64::from(u32::try_from(n % 6).unwrap());
            let row = f64::from(u32::try_from(n / 6).unwrap());
            let (gx, gz) = (col * 600.0, row * 600.0);
            // Each player walks a little toward the origin, the others stay.
            let pull = if n % 3 == 0 {
                f64::from(tick) * 9.0
            } else {
                0.0
            };
            let at = [(gx - pull).max(0.0) + 0.5, 64.0, (gz - pull).max(0.0) + 0.5];
            link.acted(go(who(n), at));
        }
        let r = stepper.step().unwrap();
        digests.push(r.digest);
        outputs.push(r.outputs.unwrap_or_default());
    }
    let seen = log.lock().unwrap().clone();
    (seen, digests, outputs)
}

#[test]
fn a_plugin_sees_the_same_and_ticks_hash_the_same_at_1_2_4_and_8_workers() {
    let one = scenario(1);
    assert!(
        one.0.iter().any(|l| l.ends_with("rows 24")),
        "the plugin sees the players"
    );
    for workers in [2, 4, 8] {
        let many = scenario(workers);
        assert_eq!(one.0, many.0, "what the plugin saw, {workers} workers");
        assert_eq!(one.1, many.1, "tick digests, {workers} workers");
        assert_eq!(one.2, many.2, "tick outputs, {workers} workers");
    }
}

fn go(uuid: Uuid, at: [f64; 3]) -> Acted {
    let movement = Movement {
        position: Some(at),
        rotation: None,
        on_ground: false,
        horizontal_collision: false,
    };
    Acted::new(uuid, ClientAction::Move(movement)).unwrap()
}
