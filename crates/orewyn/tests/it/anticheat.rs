//! The first-party anti-cheat in a real instance: players that move as the
//! vanilla client does are left alone, and cheats are not
//! ([ADR 0460](../../../../docs/adr/0460-predictive-movement-checks.md)).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::sync::Arc;

use crate::common;

use common::examples::example_of;
use common::inventory::wear_elytra;
use common::movement::{PATIENCE, teleport};
use common::plugins::Dir;
use common::traces::{Course, Tick, Trace, names};
use common::walking::{turns, walk_as_vanilla};
use common::worlds::{join, seen};
use orewyn::{Instance, WorldProviders};
use orewyn_testclient::Seen;

/// Where a cheat puts the client after so many moves.
type Cheat = fn(f64) -> [f64; 3];

/// Starts an instance with the world of a trace and the anti-cheat.
async fn start(trace: &Trace, settings: &str) -> (Instance, Dir) {
    let providers = WorldProviders::default().generator("test:course", Course::of(trace));
    let dir = example_of("orewyn_anticheat_movement").set(
        "anticheat:movement",
        &format!("worlds = [\"orewyn:*\"]\nsettings = {{ {settings} }}"),
    );
    // The anti-cheat judges nobody who may fly.
    let mode = if trace.fly { "creative" } else { "survival" };
    let extra = format!(
        "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
         [worlds]\ndefault = \"orewyn:course\"\nview-distance = 4\n\
         [worlds.\"orewyn:course\"]\ngenerator = \"test:course\"\nphysics = \"vanilla:physics\"\n\
         spawn = {:?}\ngame-mode = \"{mode}\"\n",
        trace.start
    );
    let config = common::plugins::config(&dir, &extra);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap();
    (instance, dir)
}

/// Plays moves in the world of a trace and gives what the client saw.
async fn play(trace: &Trace, settings: &str, moves: &[Tick]) -> Vec<(usize, Seen)> {
    let glides = moves.iter().any(|t| t.glide);
    play_with(glides, trace, settings, moves).await
}

async fn play_with(
    elytra: bool,
    trace: &Trace,
    settings: &str,
    moves: &[Tick],
) -> Vec<(usize, Seen)> {
    let (instance, _dir) = start(trace, settings).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    assert!(ann.wait_for_chunks(81, PATIENCE).await.unwrap());
    seen(&mut ann, 300).await;
    if elytra {
        wear_elytra(&instance, &mut ann, "Ann").await;
    }
    let mut got = walk_as_vanilla(&mut ann, moves).await;
    let rest = seen(&mut ann, 500).await;
    got.extend(rest.into_iter().map(|s| (moves.len(), s)));
    instance.shutdown().await;
    got
}

/// What the anti-cheat did to a player: setbacks and alerts.
fn trouble(got: &[(usize, Seen)]) -> Vec<&(usize, Seen)> {
    got.iter()
        .filter(|(_, s)| teleport(s) || matches!(s, Seen::Message(m) if m.contains("Anti-cheat")))
        .collect()
}

/// No allowance, and no kick, so that a failure tells each move that did not fit.
const FORGIVE_NOTHING: &str =
    "predict-allowance = \"0\", predict-kick-after = \"0\", kick-after = \"0\"";

/// Nothing is forgiven here: each move of the vanilla player has to fit.
#[tokio::test(flavor = "multi_thread")]
async fn every_recorded_walk_of_the_vanilla_player_passes_without_an_allowance() {
    let mut walks = tokio::task::JoinSet::new();
    let turns = turns();
    for name in names() {
        let turns = Arc::clone(&turns);
        walks.spawn(async move {
            let _turn = turns.acquire_owned().await.unwrap();
            let trace = Trace::read(&name);
            let got = play(&trace, FORGIVE_NOTHING, &trace.moves).await;
            let bad: Vec<String> = trouble(&got).iter().map(|s| format!("{s:?}")).collect();
            (name, bad)
        });
    }
    let bad: Vec<_> = walks
        .join_all()
        .await
        .into_iter()
        .filter(|(_, bad)| !bad.is_empty())
        .collect();
    assert!(bad.is_empty(), "{bad:#?}");
}

/// The course for the cheats: a floor at y = 105 up to x = 5, then water.
fn arena() -> Trace {
    Trace::read("water")
}

/// Moves that no key of the vanilla client makes: `at` gives the position
/// after each tick, from the start of the course.
fn cheat(ticks: u32, start: [f64; 3], at: impl Fn(f64) -> [f64; 3]) -> Vec<Tick> {
    let still = (0..5).map(|_| [0.0; 3]);
    let moves = (1..=ticks).map(|i| at(f64::from(i)));
    still
        .chain(moves)
        .map(|by| Tick {
            pos: [start[0] + by[0], start[1] + by[1], start[2] + by[2]],
            rot: [-90.0, 0.0],
            ground: true,
            wall: false,
            sprint: true,
            sneak: false,
            glide: false,
        })
        .collect()
}

#[tokio::test(flavor = "multi_thread")]
async fn each_cheat_is_set_back_before_it_gets_a_block_ahead() {
    let cheats: [(&str, u32, Cheat); 5] = [
        ("fly up", 40, |i| [0.0, i * 0.2, 0.0]),
        ("hover", 40, |i| [0.0, (i * 0.42).min(1.26), 0.0]),
        ("high jump", 1, |_| [0.0, 1.2, 0.0]),
        ("speed", 10, |i| [i * 0.45, 0.0, 0.0]),
        ("walk on water", 60, |i| [i * 0.28, 0.0, 0.0]),
    ];
    let mut runs = tokio::task::JoinSet::new();
    for (name, ticks, at) in cheats {
        runs.spawn(async move {
            let trace = arena();
            let moves = cheat(ticks, trace.start, at);
            let got = play(&trace, "predict-kick-after = \"0\"", &moves).await;
            (name, format!("{got:?}"), set_back(&got, trace.start))
        });
    }
    for (name, got, back) in runs.join_all().await {
        let back = back.unwrap_or_else(|| panic!("{name} was not set back: {got}"));
        // Up to the water a walk is legal.
        let far = if name == "walk on water" { 6.5 } else { 1.0 };
        assert!(back.0 < far && back.1 < 1.3, "{name}: {back:?}");
    }
}

/// How far from the start the first setback put the player: along x and up.
fn set_back(got: &[(usize, Seen)], start: [f64; 3]) -> Option<(f64, f64)> {
    got.iter().find_map(|(_, s)| match s {
        Seen::Teleport { position, .. } => Some((position.0 - start[0], position.1 - start[1])),
        _ => None,
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_player_who_keeps_cheating_is_kicked() {
    let trace = arena();
    let moves = cheat(1, trace.start, |_| [0.0, 1.2, 0.0]);
    let got = play(&trace, "predict-kick-after = \"1\"", &moves).await;
    let kicked = |s: &Seen| matches!(s, Seen::Disconnected(why) if why.contains("movement check"));
    assert!(got.iter().any(|(_, s)| kicked(s)), "{got:?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_client_that_glides_without_an_elytra_is_set_back() {
    let trace = Trace::read("glide");
    let got = play_with(false, &trace, "predict-kick-after = \"0\"", &trace.moves).await;
    assert!(set_back(&got, trace.start).is_some(), "{got:?}");
}
