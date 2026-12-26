//! A client reads too slowly and a command of the kernel does not fit in its queue. The
//! replay has no such client, and still runs the same ticks.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use orewyn::kernel::EventSettings;
use orewyn::kernel::replay::{Stepper, TickRecord};
use orewyn::model::{EdgeLink, Fed, WorldSet};

use crate::kernel::circuit_regions::world;
use crate::kernel::common::{join_rx, parts_full};

/// More than a player's command queue holds.
const MORE_THAN_QUEUE: usize = 300;

/// A kernel with one world of chunks, and the link to it.
fn kernel() -> (Stepper, EdgeLink) {
    let worlds = WorldSet::default();
    let id = worlds.default.clone();
    let (mut parts, link) = parts_full(Vec::new(), worlds, 3, EventSettings::default());
    let mut chunks = world(false);
    // As an instance does, so that the recording says which chunk steps each tick ran.
    chunks.settings.beside_ticks = true;
    parts.chunk_worlds = BTreeMap::from([(id, chunks)]);
    (Stepper::new(parts, true), link)
}

fn says(record: &TickRecord, what: &str) -> bool {
    record.outputs.iter().flatten().any(|l| l.contains(what))
}

/// Changes a block in view in every tick until the player is told, and records the ticks.
fn change_until_told(stepper: &mut Stepper, link: &EdgeLink, into: &mut Vec<TickRecord>) {
    let deadline = Instant::now() + Duration::from_mins(1);
    loop {
        assert!(Instant::now() < deadline, "no chunk change");
        let block = ["stone", "air"][into.len() % 2];
        link.console(format!("setblock 0 70 0 {block}"));
        into.push(stepper.step().unwrap());
        if into.last().is_some_and(|r| says(r, "ChunkChanged")) {
            return;
        }
    }
}

#[test]
fn a_recording_with_a_full_command_queue_replays_the_same_ticks() {
    let (mut stepper, link) = kernel();
    // Never read: it fills, as the queue of a client that stopped reading does.
    let (_, _unread) = join_rx(&link, "slow");
    let mut recorded = Vec::new();
    change_until_told(&mut stepper, &link, &mut recorded);
    for message in 0..MORE_THAN_QUEUE {
        link.console(format!("say {message}"));
        if message % 20 == 19 {
            recorded.push(stepper.step().unwrap());
        }
    }
    // The queue is full, so this change does not fit and the chunk leaves the player's view.
    change_until_told(&mut stepper, &link, &mut recorded);
    for block in ["stone", "air", "stone", "air"] {
        link.console(format!("setblock 0 70 0 {block}"));
        recorded.push(stepper.step().unwrap());
    }

    let (mut again, link) = kernel();
    let mut held = Vec::new();
    for record in &recorded {
        for input in &record.inputs {
            if let fed @ Fed::Commands(_) = link.feed(input.clone()) {
                held.push(fed);
            }
        }
        again.follow(record);
        let replayed = again.step().unwrap();
        assert_eq!(replayed.outputs, record.outputs, "tick {}", record.tick);
    }
}
