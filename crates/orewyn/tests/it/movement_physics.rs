//! `vanilla:physics` moves a player as the vanilla game does: every recorded
//! course, to the last digit, on each tick
//! ([ADR-0214](../../../../docs/adr/ADR-0214-player-movement-in-vanilla-physics.md)).

use crate::common::clock::count_ticks;
use std::sync::Arc;

use crate::common;

use common::clients::only;
use common::inventory::wear_elytra;
use common::movement::{PATIENCE, teleport};
use common::traces::{Blocks, Course, Trace, mob_names, names};
use common::walking::{turns, walk_as_vanilla};
use common::worlds::{join, seen};
use orewyn::instance::{Instance, WorldProviders};
use orewyn::kernel::walker;
use orewyn::tools::testclient::Seen;
use orewyn::vanilla::physics::VanillaPhysics;
use orewyn_shared::world::physics::{Build, Drive, Keys, Mover, Physics};

pub(crate) fn physics() -> VanillaPhysics {
    let report = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1/reports/collision.json"
    );
    let report = std::fs::read_to_string(report).unwrap();
    VanillaPhysics::from_report(&report, &common::flat::registry()).unwrap()
}

/// The first tick of a course that the physics gets wrong.
fn differs(physics: &VanillaPhysics, name: &str) -> Option<String> {
    let trace = Trace::read(name);
    assert_eq!(trace.steering.len(), trace.moves.len(), "{name}");
    let blocks = Blocks::of(&trace);
    let mut body = Mover::at(Build::PLAYER, trace.start.into());
    body.glider = trace.elytra;
    body.flying = trace.fly;
    for (tick, (steering, vanilla)) in trace.steering.iter().zip(&trace.moves).enumerate() {
        [body.yaw, body.pitch] = steering.rot;
        body.effects = steering.effects;
        physics.tick(&blocks, &mut body, steering.keys);
        let got = (
            <[f64; 3]>::from(body.pos),
            body.on_ground,
            body.wall,
            body.sprinting,
            body.gliding,
        );
        let want = (
            vanilla.pos,
            vanilla.ground,
            vanilla.wall,
            vanilla.sprint,
            vanilla.glide,
        );
        if got != want {
            return Some(format!("{name} tick {tick}: {got:?} is not {want:?}"));
        }
    }
    None
}

/// What the keys of a tick make a mob's AI ask: the inputs at the case's speed.
fn drive(keys: Keys, trace: &Trace) -> Drive {
    let speed = trace.speed;
    let axis = |plus: bool, minus: bool| f32::from(u8::from(plus)) - f32::from(u8::from(minus));
    Drive {
        side: speed * axis(keys.left, keys.right),
        ahead: speed * axis(keys.forward, keys.back),
        speed,
        jump: keys.jump,
        floats: trace.floats,
        flight: None,
    }
}

/// The first tick of a mob's course that the physics gets wrong.
fn mob_differs(physics: &VanillaPhysics, name: &str) -> Option<String> {
    let trace = Trace::read(name);
    assert_eq!(trace.steering.len(), trace.moves.len(), "{name}");
    let blocks = Blocks::of(&trace);
    let mut body = walker(trace.mob.as_deref().unwrap(), trace.start).unwrap();
    for (tick, (steering, vanilla)) in trace.steering.iter().zip(&trace.moves).enumerate() {
        body.yaw = steering.rot[0];
        body.effects = steering.effects;
        physics.live(&blocks, &mut body, drive(steering.keys, &trace));
        let got = (<[f64; 3]>::from(body.pos), body.on_ground, body.wall);
        let want = (vanilla.pos, vanilla.ground, vanilla.wall);
        if got != want {
            return Some(format!("{name} tick {tick}: {got:?} is not {want:?}"));
        }
    }
    None
}

#[test]
fn every_recorded_mob_course_is_walked_as_vanilla_walks_it() {
    let physics = physics();
    let wrong: Vec<String> = mob_names()
        .iter()
        .filter_map(|name| mob_differs(&physics, name))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

/// Walks a course on an instance that only has its own checks, and gives the
/// setbacks.
async fn setbacks(name: String) -> (String, Vec<Seen>) {
    let trace = Trace::read(&name);
    let providers = WorldProviders::default().generator("test:course", Course::of(&trace));
    let mode = if trace.fly { "creative" } else { "survival" };
    let extra = format!(
        "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
         [worlds]\ndefault = \"orewyn:course\"\nview-distance = 4\n\
         [worlds.\"orewyn:course\"]\ngenerator = \"test:course\"\nphysics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\n\
         spawn = {:?}\ngame-mode = \"{mode}\"\n",
        trace.start
    );
    let dir = only("");
    let config = common::plugins::config(&dir, &extra);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    assert!(ann.wait_for_chunks(81, PATIENCE).await.unwrap());
    seen(&mut ann, 300).await;
    if trace.elytra {
        wear_elytra(&instance, &mut ann, "Ann").await;
    }
    let mut got: Vec<Seen> = walk_as_vanilla(&mut ann, &trace.moves)
        .await
        .into_iter()
        .map(|(_, s)| s)
        .collect();
    got.extend(seen(&mut ann, 500).await);
    got.retain(teleport);
    instance.shutdown().await;
    (name, got)
}

#[tokio::test(flavor = "multi_thread")]
async fn the_instance_refuses_no_move_of_a_recorded_course() {
    let mut walks = tokio::task::JoinSet::new();
    let turns = turns();
    for name in names() {
        let turns = Arc::clone(&turns);
        walks.spawn(async move {
            let _turn = turns.acquire_owned().await.unwrap();
            setbacks(name).await
        });
    }
    let mut refused = walks.join_all().await;
    refused.retain(|(_, got)| !got.is_empty());
    assert!(refused.is_empty(), "{refused:#?}");
}

/// A recorder that keeps old block contacts throws the walker up where it
/// stands, far past the columns.
#[test]
fn the_bubbles_course_is_lifted_only_by_its_columns() {
    let moves = Trace::read("bubbles").moves;
    assert!(moves.iter().any(|m| m.pos[0] > 12.0 && m.pos[1] < 101.0));
    let thrown = moves
        .windows(2)
        .any(|w| w[0].pos[0] > 21.0 && w[1].pos[1] - w[0].pos[1] > 0.2);
    assert!(!thrown);
}

#[test]
fn every_recorded_course_is_walked_as_vanilla_walks_it() {
    let physics = physics();
    let wrong: Vec<String> = names()
        .iter()
        .filter_map(|name| differs(&physics, name))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
