//! A client reads too slowly and a command of the kernel does not fit in its queue: a chunk
//! change that was dropped comes again as the whole chunk, and a view centre, a forget or a view
//! distance comes again as it was. A replay has no such client, and still runs the same ticks.

use crate::common::clock;
use std::collections::BTreeMap;
use std::time::Duration;

use orewyn_kernel::replay::{Stepper, TickRecord};
use orewyn_kernel::{CommandEnv, EventSettings, PlayerSettings};
use orewyn_model::model::{EdgeLink, Fed, PlayerCommand, WorldSet};
use orewyn_shared::world::ChunkPos;

use tokio::sync::mpsc::Receiver;

use crate::kernel::circuit_regions::world;
use crate::kernel::common::{join_rx, parts_full};

mod held;
mod kept;
mod settings;

/// More than a player's command queue holds.
const MORE_THAN_QUEUE: usize = 300;

/// A kernel with one world of chunks, and the link to it.
fn kernel() -> (Stepper, EdgeLink) {
    kernel_with(PlayerSettings::default())
}

/// [`kernel`] with these settings of players.
fn kernel_with(players: PlayerSettings) -> (Stepper, EdgeLink) {
    kernel_of(players, |_| {})
}

/// [`kernel_with`] and what `admin` sets for the commands.
fn kernel_of(
    mut players: PlayerSettings,
    admin: impl FnOnce(&mut CommandEnv),
) -> (Stepper, EdgeLink) {
    let worlds = WorldSet::default();
    let id = worlds.default.clone();
    // A spawn is otherwise spread across chunks that generate beside the ticks, and the
    // player could be teleported into the queue before it is full.
    players.pinned_spawns.insert(id.clone());
    let (mut parts, link) = parts_full(Vec::new(), worlds, 3, EventSettings::default());
    let mut chunks = world(false);
    // As an instance does, so that the recording says which chunk steps each tick ran.
    chunks.settings.beside_ticks = true;
    parts.chunk_worlds = BTreeMap::from([(id, chunks)]);
    parts.players = players;
    admin(&mut parts.commands);
    (Stepper::new(parts, true), link)
}

fn says(record: &TickRecord, what: &str) -> bool {
    record.outputs.iter().flatten().any(|l| l.contains(what))
}

/// Changes a block in view in every tick until the player is told, and records the ticks.
fn change_until_told(stepper: &mut Stepper, link: &EdgeLink, into: &mut Vec<TickRecord>) {
    let deadline = clock::now() + Duration::from_mins(1);
    loop {
        assert!(clock::now() < deadline, "no chunk change");
        let block = ["stone", "air"][into.len() % 2];
        link.console(format!("setblock 0 70 0 {block}"));
        into.push(stepper.step().unwrap());
        if into.last().is_some_and(|r| says(r, "ChunkChanged")) {
            return;
        }
    }
}

/// Fills the queue, makes a change while it is full, then reads: the command that `told`
/// matches comes in the next tick, before any chunk, and only once. Returns the ticks.
fn sent_again(
    stepper: &mut Stepper,
    link: &EdgeLink,
    queue: &mut Receiver<PlayerCommand>,
    change: impl FnOnce(),
    told: fn(&PlayerCommand) -> bool,
) -> Vec<TickRecord> {
    let mut ticks = Vec::new();
    for message in 0..MORE_THAN_QUEUE {
        link.console(format!("say {message}"));
        if message % 20 == 19 {
            ticks.push(stepper.step().unwrap());
        }
    }
    change();
    // Long enough for rain to start to show.
    for _ in 0..40 {
        ticks.push(stepper.step().unwrap());
    }
    assert!(!drain(queue).iter().any(told), "the queue was not full");
    ticks.push(stepper.step().unwrap());
    let sent = drain(queue);
    let value = sent.iter().position(told);
    let chunks = sent
        .iter()
        .position(|c| matches!(c, PlayerCommand::Chunks(_)));
    assert!(value.is_some(), "not sent again");
    assert!(
        chunks.is_none_or(|at| value < Some(at)),
        "chunks came first"
    );
    ticks.push(stepper.step().unwrap());
    assert!(!drain(queue).iter().any(told), "sent twice");
    ticks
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
    assert_replays_in(PlayerSettings::default(), recorded);
}

/// [`assert_replays`] in a kernel with these settings of players.
fn assert_replays_in(players: PlayerSettings, recorded: &[TickRecord]) {
    assert_replays_on(kernel_with(players), recorded);
}

/// [`assert_replays`] on a kernel that has not stepped yet.
fn assert_replays_on((mut again, link): (Stepper, EdgeLink), recorded: &[TickRecord]) {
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

/// Reads all that waits in the queue, so that it is empty afterwards.
fn drain(queue: &mut Receiver<PlayerCommand>) -> Vec<PlayerCommand> {
    std::iter::from_fn(|| queue.try_recv().ok()).collect()
}

/// Reads all that waits in the queue, and says whether the chunk at the origin is in it.
fn sends_the_origin(queue: &mut Receiver<PlayerCommand>) -> bool {
    let commands = drain(queue);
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

#[test]
fn a_view_centre_and_a_forget_that_did_not_fit_are_sent_again() {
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
    // Far enough for every chunk of the old view to leave it.
    link.console("tp slow 2000 70 0".to_owned());
    for _ in 0..5 {
        ticks.push(stepper.step().unwrap());
    }
    let full = drain(&mut queue);
    assert!(!full.iter().any(is_new_centre), "the queue was not full");
    ticks.push(stepper.step().unwrap());
    let sent = drain(&mut queue);
    let centre = sent.iter().position(is_new_centre);
    let chunks = sent
        .iter()
        .position(|c| matches!(c, PlayerCommand::Chunks(_)));
    assert!(centre.is_some(), "the centre was not sent again");
    assert!(
        chunks.is_none_or(|at| centre < Some(at)),
        "chunks came first"
    );
    assert!(
        sent.iter()
            .any(|c| matches!(c, PlayerCommand::Forget(gone) if gone.contains(&(0, 0)))),
        "the forget was not sent again"
    );
    ticks.push(stepper.step().unwrap());
    let after = drain(&mut queue);
    let again = |c: &PlayerCommand| is_new_centre(c) || matches!(c, PlayerCommand::Forget(_));
    assert!(!after.iter().any(again), "sent twice");
    assert_replays(&ticks);
}

/// Whether the command centres the view where the player was teleported to.
fn is_new_centre(command: &PlayerCommand) -> bool {
    matches!(command, PlayerCommand::ViewCenter { x: 125, z: 0 })
}
