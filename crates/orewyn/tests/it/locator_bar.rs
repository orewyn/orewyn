//! The locator bar: what a client is told as another player moves, sneaks, hides and leaves, and
//! what `/waypoint` changes (issue 416).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::building::{item, joined, start, world};
use common::logs;
use common::movement::PATIENCE;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    WaypointOperation as Op, WaypointTarget as Target,
};
use orewyn::tools::testclient::{Seen, TestClient};

/// Everything the client sees for a while, waypoints too.
async fn seen(client: &mut TestClient, ms: u64) -> Vec<Seen> {
    client.seen_for(Duration::from_millis(ms)).await.unwrap()
}

/// What a client was told about a waypoint: the operation, the target, and the colour and style.
type Told = (Op, Target, Option<[u8; 3]>, String);

fn told(seen: &[Seen]) -> Vec<Told> {
    let waypoints = seen.iter().filter_map(|s| match s {
        Seen::Waypoint(w) => Some(w),
        _ => None,
    });
    waypoints
        .map(|w| {
            let icon = &w.waypoint.icon;
            let style = icon.style.to_string();
            (w.operation, w.waypoint.target.clone(), icon.color, style)
        })
        .collect()
}

/// What the client is told until there are `count` changes, plus what follows shortly.
async fn next(client: &mut TestClient, count: usize) -> Vec<Told> {
    let mut got = told(&seen(client, 300).await);
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while got.len() < count && tokio::time::Instant::now() < deadline {
        got.extend(told(&seen(client, 200).await));
    }
    got
}

fn plain(op: Op, target: Target) -> Told {
    (op, target, None, "minecraft:default".to_owned())
}

fn block(x: i32) -> Target {
    Target::Vec3i {
        position: orewyn::tools::testclient::protocol::generated::types::Vec3i {
            x: orewyn::tools::testclient::protocol::VarInt(x),
            y: orewyn::tools::testclient::protocol::VarInt(63),
            z: orewyn::tools::testclient::protocol::VarInt(0),
        },
    }
}

fn chunk(x: i32) -> Target {
    Target::Chunk {
        x: orewyn::tools::testclient::protocol::VarInt(x),
        z: orewyn::tools::testclient::protocol::VarInt(0),
    }
}

fn gone() -> Told {
    plain(Op::Untrack, Target::Empty)
}

async fn run(instance: &Instance, client: &mut TestClient, line: &str, count: usize) -> Vec<Told> {
    instance.command(line);
    next(client, count).await
}

#[tokio::test]
async fn a_client_follows_another_player_at_every_distance() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    assert!(told(&seen(&mut ann, 300).await).is_empty(), "nobody else");
    let mut bob = joined(&instance, "Bob").await;
    assert_eq!(next(&mut ann, 1).await, [plain(Op::Track, block(0))]);

    let tp = |x: &str| format!("tp Bob {x} 63 0.5");
    let one_step = run(&instance, &mut ann, &tp("1.5"), 1).await;
    assert_eq!(one_step, [plain(Op::Update, block(1))]);
    // Past the view of two chunks, only the chunk is told.
    let far = run(&instance, &mut ann, &tp("100.5"), 1).await;
    assert_eq!(far, [plain(Op::Track, chunk(6))]);
    let next_chunk = run(&instance, &mut ann, &tp("116.5"), 1).await;
    assert_eq!(next_chunk, [plain(Op::Update, chunk(7))]);
    // Past 332 blocks, only the direction: east of the receiver is a quarter turn back.
    let very_far = run(&instance, &mut ann, &tp("1000.5"), 1).await;
    let angle = -std::f32::consts::FRAC_PI_2;
    assert_eq!(very_far, [plain(Op::Track, Target::Azimuth { angle })]);
    let back = run(&instance, &mut ann, &tp("2.5"), 1).await;
    assert_eq!(back, [plain(Op::Track, block(2))]);

    bob.sneak(true).await.unwrap();
    assert_eq!(next(&mut ann, 1).await, [gone()]);
    bob.sneak(false).await.unwrap();
    assert_eq!(next(&mut ann, 1).await, [plain(Op::Track, block(2))]);

    bob.set_creative_slot(5, item("carved_pumpkin"))
        .await
        .unwrap();
    assert_eq!(next(&mut ann, 1).await, [gone()]);
    bob.set_creative_slot(5, item("diamond_helmet"))
        .await
        .unwrap();
    assert_eq!(next(&mut ann, 1).await, [plain(Op::Track, block(2))]);

    let off = run(&instance, &mut ann, "gamerule locator_bar false", 1).await;
    assert_eq!(off, [gone()]);
    let none = run(&instance, &mut ann, &tp("100.5"), 0).await;
    assert!(none.is_empty(), "{none:?}");
    let on = run(&instance, &mut ann, "gamerule locator_bar true", 1).await;
    assert_eq!(on, [plain(Op::Track, chunk(6))]);

    drop(bob);
    assert_eq!(next(&mut ann, 1).await, [gone()]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_who_stands_still_hears_of_every_change_that_concerns_it() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    assert_eq!(next(&mut ann, 1).await, [plain(Op::Track, block(0))]);
    // A third player who comes and goes changes nothing about the second.
    let cal = joined(&instance, "Cal").await;
    assert_eq!(next(&mut ann, 1).await, [plain(Op::Track, block(0))]);
    drop(cal);
    assert_eq!(next(&mut ann, 1).await, [gone()]);

    // Only the receiver moves: a block is kept, and a chunk that comes into view is not.
    let away = run(&instance, &mut ann, "tp Ann 100.5 63 0.5", 0).await;
    assert!(away.is_empty(), "{away:?}");
    bob.sneak(true).await.unwrap();
    assert_eq!(next(&mut ann, 1).await, [gone()]);
    bob.sneak(false).await.unwrap();
    assert_eq!(next(&mut ann, 1).await, [plain(Op::Track, chunk(0))]);
    let near = run(&instance, &mut ann, "tp Ann 1.5 63 0.5", 1).await;
    assert_eq!(near, [plain(Op::Track, block(0))]);

    // Only spectators see a spectator.
    let hidden = run(&instance, &mut ann, "gamemode spectator Bob", 1).await;
    assert_eq!(hidden, [gone()]);
    let seen_again = run(&instance, &mut ann, "gamemode spectator Ann", 1).await;
    assert_eq!(seen_again, [plain(Op::Track, block(0))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn the_waypoint_command_changes_an_icon_that_is_saved() {
    let dir = tempfile::tempdir().unwrap();
    let extra = world("creative", 0.5, Some(dir.path()));
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let bob = joined(&instance, "Bob").await;
    assert_eq!(next(&mut ann, 1).await, [plain(Op::Track, block(0))]);

    let styled = |color: Option<[u8; 3]>, style: &str| {
        [gone(), (Op::Track, block(0), color, style.to_owned())]
    };
    let default = "minecraft:default";
    let red = Some([0xff, 0x55, 0x55]);
    let got = run(&instance, &mut ann, "waypoint modify Bob color red", 2).await;
    assert_eq!(got, styled(red, default));
    let got = run(&instance, &mut ann, "waypoint modify Bob color hex 0a8", 2).await;
    assert_eq!(got, styled(Some([0, 0xaa, 0x88]), default));
    let got = run(&instance, &mut ann, "waypoint modify Bob color reset", 2).await;
    assert_eq!(got, styled(None, default));
    let got = run(
        &instance,
        &mut ann,
        "waypoint modify Bob style set minecraft:bowtie",
        2,
    )
    .await;
    assert_eq!(got, styled(None, "minecraft:bowtie"));

    let from = logs::lines().len();
    let none = run(&instance, &mut ann, "waypoint modify Bob color hex 12", 0).await;
    assert!(none.is_empty(), "{none:?}");
    assert!(logs::has_line_since(from, &["Invalid hex color code '12'"]));
    let from = logs::lines().len();
    run(&instance, &mut ann, "waypoint list", 0).await;
    let list = "2 waypoint(s) in orewyn:world: Ann, Bob";
    assert!(logs::has_line_since(from, &[list]), "{:#?}", logs::lines());

    drop(bob);
    assert_eq!(next(&mut ann, 1).await, [gone()]);
    let _bob = joined(&instance, "Bob").await;
    let saved = (Op::Track, block(0), None, "minecraft:bowtie".to_owned());
    assert_eq!(next(&mut ann, 1).await, [saved]);
    instance.shutdown().await;
}
