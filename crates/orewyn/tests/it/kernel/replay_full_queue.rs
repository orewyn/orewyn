//! A client reads too slowly and a command of the kernel does not fit in its queue: a chunk
//! change that was dropped comes again as the whole chunk. A replay has no such client, and
//! still runs the same ticks.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use orewyn::kernel::EventSettings;
use orewyn::kernel::replay::{Stepper, TickRecord};
use orewyn::model::{EdgeLink, Fed, PlayerCommand, WorldSet};
use orewyn_shared::world::ChunkPos;

use tokio::sync::mpsc::Receiver;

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
    // The queue is full, so this change does not fit and the chunk waits to be sent again.
    change_until_told(&mut stepper, &link, &mut recorded);
    for block in ["stone", "air", "stone", "air"] {
        link.console(format!("setblock 0 70 0 {block}"));
        recorded.push(stepper.step().unwrap());
    }

    assert_replays(&recorded);
}

/// Runs the recorded inputs in a new kernel, which has no client, and compares each tick.
fn assert_replays(recorded: &[TickRecord]) {
    let (mut again, link) = kernel();
    let mut held = Vec::new();
    for record in recorded {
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

/// Reads all that waits in the queue, and says whether the chunk at the origin is in it.
fn sends_the_origin(queue: &mut Receiver<PlayerCommand>) -> bool {
    // All of it is read before the search, so that the queue is empty afterwards.
    let commands: Vec<_> = std::iter::from_fn(|| queue.try_recv().ok()).collect();
    let origin = ChunkPos { x: 0, z: 0 };
    commands.iter().any(
        |command| matches!(command, PlayerCommand::Chunks(c) if c.iter().any(|c| c.pos == origin)),
    )
}

#[test]
fn a_chunk_change_that_did_not_fit_is_sent_again_to_a_player_who_stands_still() {
    let (mut stepper, link) = kernel();
    let (_, mut queue) = join_rx(&link, "slow");
    let mut ticks = Vec::new();
    change_until_told(&mut stepper, &link, &mut ticks);
    assert!(sends_the_origin(&mut queue), "the chunk was never sent");
    for message in 0..MORE_THAN_QUEUE {
        link.console(format!("say {message}"));
        if message % 20 == 19 {
            ticks.push(stepper.step().unwrap());
        }
    }
    // The queue is full now. The change is dropped, and so is the chunk while nothing reads.
    link.console("setblock 0 70 0 glass".to_owned());
    for _ in 0..5 {
        ticks.push(stepper.step().unwrap());
    }
    assert!(!sends_the_origin(&mut queue), "the queue was not full");
    ticks.push(stepper.step().unwrap());
    assert!(sends_the_origin(&mut queue), "the chunk was not sent again");
    ticks.push(stepper.step().unwrap());
    assert!(!sends_the_origin(&mut queue), "the chunk was sent twice");
    assert_replays(&ticks);
}
