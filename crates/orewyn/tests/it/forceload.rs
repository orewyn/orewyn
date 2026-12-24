//! Chunk tickets: a forced chunk ticks with nobody near it, also after a restart, and a portal
//! keeps the chunks that a traveller came out in ([ADR i0415]).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::storage::anvil::WorldFolder;

use crate::common;
use common::building::{joined, start, world};
use common::logs;
use common::portals::{arrives, build_frame, light, save, start as start_portals};

/// Runs a console line until the answer has `answer` in it.
pub(crate) async fn answers(instance: &Instance, line: &str, answer: &str) {
    let from = logs::lines().len();
    for attempt in 0..300 {
        // A line that changes something runs once; the others wait for the world to get there.
        if attempt % 10 == 0 {
            instance.command(line);
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
        if logs::has_line_since(from, &[answer]) {
            return;
        }
    }
    panic!("`{line}` did not answer `{answer}`: {:#?}", logs::lines());
}

/// Water and farmland far from every player: the water flows by a scheduled tick, the farmland
/// high above it dries to dirt by a random one.
pub(crate) async fn ticks_at(instance: &Instance, x: i32) {
    let changed = "Changed the block";
    answers(instance, &format!("setblock {x} 70 1000 water"), changed).await;
    answers(
        instance,
        &format!("setblock {x} 100 1002 farmland"),
        changed,
    )
    .await;
    // `fill` finds the block to replace only once the tick has made it.
    let filled = "Successfully filled 1 block(s)";
    let flowed = format!("fill {x} 69 1000 {x} 69 1000 stone replace water");
    answers(instance, &flowed, filled).await;
    let dried = format!("fill {x} 100 1002 {x} 100 1002 stone replace dirt");
    answers(instance, &dried, filled).await;
}

#[tokio::test]
async fn a_forced_chunk_ticks_with_nobody_near_and_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let extra = world("creative", 0.5, Some(dir.path()));
    let instance = start(&extra, "stone").await;
    answers(&instance, "gamerule random_tick_speed 4096", "is now set").await;
    for (line, answer) in [
        ("forceload query", "No force loaded chunks were found"),
        ("forceload add 1000 1000", "Marked chunk [62, 62] in"),
        ("forceload add 1000 1000", "No chunks were marked"),
        (
            "forceload add -1 0 16 0",
            "Marked 3 chunks in orewyn:world from [-1, 0] to [1, 0]",
        ),
        ("forceload remove 16 0", "Unmarked chunk [1, 0]"),
        ("forceload remove 16 0", "No chunks were removed"),
        (
            "forceload query 1000 1000",
            "Chunk at [62, 62] in orewyn:world is marked",
        ),
        ("forceload query 500 500", "is not marked for force loading"),
        (
            "forceload add 0 0 1000 1000",
            "maximum 256, but specified 3969",
        ),
        ("forceload add 30000000 0", "out of this world"),
        (
            "forceload query",
            "3 force loaded chunks were found in orewyn:world at: [0, 0], [-1, 0], [62, 62]",
        ),
    ] {
        answers(&instance, line, answer).await;
    }
    ticks_at(&instance, 1000).await;
    instance.shutdown().await;

    let saved = WorldFolder::new(dir.path())
        .read_tickets("minecraft:overworld")
        .unwrap();
    assert_eq!(saved.len(), 3, "{saved:?}");

    let instance = start(&extra, "stone").await;
    answers(&instance, "forceload query 1000 1000", "is marked").await;
    answers(&instance, "gamerule random_tick_speed 4096", "set").await;
    // The next block of the same chunk.
    ticks_at(&instance, 1003).await;
    answers(&instance, "forceload remove all", "Unmarked all").await;
    answers(&instance, "forceload query", "No force loaded chunks").await;
    instance.shutdown().await;
    let saved = WorldFolder::new(dir.path())
        .read_tickets("minecraft:overworld")
        .unwrap();
    assert!(saved.is_empty(), "{saved:?}");
}

#[tokio::test]
async fn a_portal_keeps_the_chunks_that_its_traveller_came_out_in() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let config = save(&path, "creative");
    let instance = start_portals(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;
    ann.move_to(2.0, 64.0, 3.5).await.unwrap();
    let nether = arrives(&mut ann).await;
    instance.shutdown().await;

    let saved = WorldFolder::new(&path)
        .read_tickets("minecraft:the_nether")
        .unwrap();
    let [ticket] = saved.as_slice() else {
        panic!("{saved:?}");
    };
    #[allow(clippy::cast_possible_truncation, reason = "a small position")]
    let chunk = |v: f64| v.floor() as i32 >> 4;
    let (x, _, z) = nether.position;
    assert_eq!((ticket.chunk.x, ticket.chunk.z), (chunk(x), chunk(z)));
    assert!((1..300).contains(&ticket.ticks_left), "{ticket:?}");
}
