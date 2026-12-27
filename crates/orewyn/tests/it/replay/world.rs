//! A replay of a world that changes by itself ends in the same state (milestone 0.2.3): water
//! flows, sand falls, fire burns and wheat grows, from scheduled and random ticks
//! ([ADR-0188](../../../../docs/adr/ADR-0188-scheduled-and-random-ticks.md)).

use crate::common;

use common::building::{state, state_of};
use common::plugins;
use common::worlds::{join, seen};
use orewyn::instance::replay::run;
use orewyn::kernel::replay::read;
use orewyn::model::Input;
use orewyn::tools::testclient::TestClient;

const SAND: [i32; 3] = [-3, 63, 3];
const FLOWED: [i32; 3] = [4, 63, 3];
const WOOL: [i32; 3] = [-1, 64, 6];
const WHEAT: [i32; 3] = [2, 63, -3];

/// The console lines that start each of the four changes. The floor's top is at y = 62.
const SCENE: [&str; 8] = [
    "gamerule random_tick_speed 300",
    "setblock 3 63 3 water",
    "setblock -3 70 3 sand",
    "setblock 0 63 6 netherrack",
    "setblock -1 64 6 white_wool",
    "setblock 0 64 6 fire",
    "fill 1 62 -3 3 62 -3 farmland[moisture=7]",
    "fill 1 63 -3 3 63 -3 wheat",
];

/// Whether the client sees that water flowed, sand landed, wool burnt and wheat grew.
fn changed(client: &TestClient) -> [bool; 4] {
    let at = |[x, y, z]: [i32; 3]| client.block_at(x, y, z);
    let grown = |block| block != state("air") && block != state_of("wheat");
    [
        at(FLOWED) != state("air"),
        at(SAND) == state("sand"),
        at(WOOL) != state("white_wool"),
        [1, 2, 3]
            .iter()
            .any(|x| grown(at([*x, WHEAT[1], WHEAT[2]]))),
    ]
}

#[tokio::test]
async fn a_session_that_floods_burns_and_grows_replays() {
    let dir = plugins::package_of("orewyn_test_flat");
    let recording =
        std::env::temp_dir().join(format!("orewyn-replay-{}-world", std::process::id()));
    let extra = format!(
        "[replay]\nrecord = true\npath = {:?}\nfull-outputs = true\n\
         [worlds]\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\ngame-mode = \"creative\"\nspawn = [0.5, 63.0, 0.5]\n\
         generator = \"test:flat\"\nlighting = \"vanilla:lighting\"\n",
        recording.display().to_string()
    );
    let instance = plugins::start(&dir, &extra).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let wait = std::time::Duration::from_mins(1);
    assert!(ann.wait_for_chunks(25, wait).await.unwrap());
    for line in SCENE {
        instance.command(line);
    }
    // Fire ticks about every two seconds.
    for _ in 0..1200 {
        if changed(&ann) == [true; 4] {
            break;
        }
        seen(&mut ann, 100).await;
    }
    assert_eq!(changed(&ann), [true; 4], "water, sand, fire, wheat");
    drop(ann);
    instance.shutdown().await;
    let mut file = read(&std::fs::read(&recording).unwrap()).unwrap();
    let _ = std::fs::remove_file(recording);

    let config = plugins::config(&dir, &extra);
    let outcome = run(&config, &file, Vec::new(), true).unwrap();
    assert_eq!(outcome.divergence, None);
    assert_eq!(outcome.ticks, file.ticks.len());

    // The comparison sees the world: without the sand, the replay differs.
    for tick in &mut file.ticks {
        drop_sand(&mut tick.inputs);
    }
    let outcome = run(&config, &file, Vec::new(), false).unwrap();
    assert!(outcome.divergence.is_some(), "the replay missed the sand");
}

/// Takes out the console lines that place sand, also from what was taken in between ticks.
fn drop_sand(inputs: &mut Vec<Input>) {
    inputs.retain(|i| !matches!(i, Input::Console(line) if line.ends_with(" sand")));
    for input in inputs {
        if let Input::Taken { inputs, .. } = input {
            drop_sand(inputs);
        }
    }
}
