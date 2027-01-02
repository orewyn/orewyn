//! Replay at the kernel: recorded inputs through a fresh kernel give the
//! same outputs, and the file reads back what was written.

use crate::common;

use std::collections::BTreeMap;
use std::time::Duration;

use common::{join_rx, parts_full, request, ticks_pass};
use orewyn_kernel::replay::{
    Header, MemorySink, Recorder, Stepper, TickRecord, read, write_header,
};
use orewyn_kernel::{EventSettings, Kernel, Recording};
use orewyn_model::model::{
    Acted, ClientAction, ClientChange, EdgeLink, Fed, Input, LoginRequest, PlayerProfile, WorldSet,
};
use proptest::prelude::*;
use uuid::Uuid;

#[derive(Debug, Clone)]
enum Op {
    Join(u8),
    Leave(u8),
    Status,
    Login(u8),
}

fn header(full: bool) -> Header {
    Header {
        default_game_mode: None,
        seeds: BTreeMap::new(),
        orewyn: "0".to_owned(),
        protocol: 1,
        tick_ms: 50,
        config: BTreeMap::from([("a".to_owned(), 1)]),
        packages: BTreeMap::new(),
        full,
    }
}

fn profile(n: u8) -> PlayerProfile {
    PlayerProfile {
        uuid: Uuid::from_u128(u128::from(n) + 1),
        name: format!("p{n}"),
    }
}

fn input(op: &Op) -> Input {
    match op {
        Op::Join(n) => Input::Joined {
            profile: profile(*n),
            connection: request().connection,
            saved: None,
        },
        Op::Leave(n) => Input::Left {
            uuid: profile(*n).uuid,
        },
        Op::Status => Input::Status(request()),
        Op::Login(n) => Input::Login(LoginRequest {
            profile: profile(*n),
            connection: request().connection,
            cookies: Vec::new(),
        }),
    }
}

fn ops() -> impl Strategy<Value = Vec<Vec<Op>>> {
    let op = prop_oneof![
        (0u8..6).prop_map(Op::Join),
        (0u8..6).prop_map(Op::Leave),
        Just(Op::Status),
        (0u8..6).prop_map(Op::Login),
    ];
    prop::collection::vec(prop::collection::vec(op, 0..4), 1..12)
}

/// The order the kernel drains the queues in: presence, then movements, then logins, then status.
fn drain_order(mut inputs: Vec<Input>) -> Vec<Input> {
    inputs.sort_by_key(|i| match i {
        Input::Joined { .. }
        | Input::Left { .. }
        | Input::LoginAbandoned { .. }
        | Input::Switching(_)
        | Input::Client { .. }
        | Input::Database(_)
        | Input::Located(_)
        | Input::Nearest(_)
        | Input::Biomes(_)
        | Input::Looked { .. }
        | Input::Placed { .. }
        | Input::Rendered(_)
        | Input::Computed(_)
        | Input::Cluster(_)
        | Input::Profiled(_)
        | Input::Folder(_)
        | Input::Fetched(_)
        | Input::Http(_)
        | Input::Said(_)
        | Input::Management(_)
        | Input::AwayData(_) => 0,
        Input::Acted(_)
        | Input::Taken { .. }
        | Input::ChunkSteps { .. }
        | Input::Console(_)
        | Input::Rcon(_) => 1,
        Input::Login(_) => 2,
        Input::Status(_) => 3,
    });
    inputs
}

/// Feeds each tick's inputs to a fresh kernel and returns what it recorded.
fn play(ticks: &[Vec<Input>]) -> Vec<TickRecord> {
    let (parts, link) = parts_full(Vec::new(), WorldSet::default(), 3, EventSettings::default());
    let mut stepper = Stepper::new(parts, true);
    let mut held = Vec::new();
    let mut out = Vec::new();
    for inputs in ticks {
        for i in inputs {
            // A dropped login answer would read as an edge that stopped waiting.
            if let fed @ (Fed::Commands(_) | Fed::Login(_)) = link.feed(i.clone()) {
                held.push(fed);
            }
        }
        out.push(stepper.step().unwrap());
    }
    out
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Record, then replay twice: the same inputs and the same digests every time.
    #[test]
    fn a_recording_replays_to_the_same_digests(plan in ops()) {
        let fed: Vec<Vec<Input>> = plan.iter().map(|t| t.iter().map(input).collect()).collect();
        let recorded = play(&fed);
        let inputs: Vec<Vec<Input>> = recorded.iter().map(|r| r.inputs.clone()).collect();
        // The tap noted exactly what the kernel drained, in the order it drained it.
        let expected: Vec<Vec<Input>> = fed.into_iter().map(drain_order).collect();
        prop_assert_eq!(&inputs, &expected);
        for _ in 0..2 {
            let again = play(&inputs);
            prop_assert_eq!(&again, &recorded);
        }
    }

    /// A file that was written reads back as the same ticks.
    #[test]
    fn the_file_reads_back_what_the_recorder_wrote(plan in ops()) {
        let fed: Vec<Vec<Input>> = plan.iter().map(|t| t.iter().map(input).collect()).collect();
        let ticks = play(&fed);
        let header = header(true);
        let sink = MemorySink::new();
        let recorder = Recorder::start(sink.writer(), &header).unwrap();
        for t in &ticks {
            recorder.send(t.clone());
        }
        drop(recorder);
        let file = read(&sink.bytes()).unwrap();
        prop_assert_eq!(file.header, header);
        prop_assert_eq!(file.ticks, ticks);
    }

    /// Whatever the bytes are, the reader returns and never panics.
    #[test]
    fn the_reader_never_panics(bytes in prop::collection::vec(any::<u8>(), 0..300), cut in 0usize..400) {
        let _ = read(&bytes);
        let mut good = Vec::new();
        let header = header(false);
        write_header(&mut good, &header).unwrap();
        good.extend_from_slice(&bytes);
        let _ = read(&good);
        let cut = cut.min(good.len());
        let _ = read(&good[..cut]);
    }
}

fn chat(link: &EdgeLink, player: Uuid, text: &str) {
    let said = ClientAction::Chat(orewyn_model::model::ChatMessage::plain(text));
    link.acted(Acted::new(player, said).unwrap());
}

#[test]
fn a_cut_file_is_an_error_not_a_prefix() {
    let ticks = play(&[vec![Input::Status(request())], vec![]]);
    let sink = MemorySink::new();
    let header = header(false);
    let recorder = Recorder::start(sink.writer(), &header).unwrap();
    for t in &ticks {
        recorder.send(t.clone());
    }
    drop(recorder);
    let bytes = sink.bytes();
    assert!(read(&bytes).is_ok());
    assert!(read(&bytes[..bytes.len() - 1]).is_err());
    assert!(read(b"NOTMAGIC....").is_err());
}

/// Joins, console lines, client changes, actions and leaves that were taken in between
/// ticks are taken at the same places by a replay.
#[tokio::test]
async fn what_was_taken_between_ticks_replays_to_the_same_digests() {
    let (mut parts, link) =
        parts_full(Vec::new(), WorldSet::default(), 3, EventSettings::default());
    parts.config.tick = Duration::from_millis(300);
    let sink = MemorySink::new();
    let recorder = Recorder::start(sink.writer(), &header(true)).unwrap();
    parts.recording = Some(Recording {
        recorder,
        full: true,
    });
    let kernel = Kernel::start(parts).unwrap();
    let pause = || orewyn_model::clock::sleep(Duration::from_millis(50));
    pause().await;
    let (ann, _ann_sees) = join_rx(&link, "Ann");
    pause().await;
    let (bob, _bob_sees) = join_rx(&link, "Bob");
    link.client(bob, ClientChange::Latency(7));
    chat(&link, ann, "one");
    chat(&link, bob, "two");
    drop(link.rcon("list".to_owned()));
    link.left(bob);
    chat(&link, ann, "three");
    ticks_pass(&kernel, 2).await;
    kernel.shutdown();
    let ticks = read(&sink.bytes()).unwrap().ticks;
    let taken = ticks.iter().flat_map(|t| &t.inputs).any(|i| {
        matches!(i, Input::Taken { inputs, .. }
            if inputs.iter().any(|i| matches!(i, Input::Joined { .. })))
    });
    assert!(taken, "no join was taken between ticks: {ticks:?}");

    let (parts, link) = parts_full(Vec::new(), WorldSet::default(), 3, EventSettings::default());
    let mut stepper = Stepper::new(parts, true);
    let mut held = Vec::new();
    for recorded in ticks {
        for i in recorded.inputs.iter().flat_map(Input::flat) {
            if let fed @ Fed::Commands(_) = link.feed(i.clone()) {
                held.push(fed);
            }
        }
        stepper.follow(&recorded);
        let replayed = stepper.step().unwrap();
        assert_eq!(replayed.inputs, recorded.inputs, "tick {}", recorded.tick);
        assert_eq!(replayed.outputs, recorded.outputs, "tick {}", recorded.tick);
    }
}
