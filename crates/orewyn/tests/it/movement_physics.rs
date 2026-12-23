//! `vanilla:physics` moves a player as the vanilla game does: every recorded
//! course, to the last digit, on each tick
//! ([ADR 0540](../../../../docs/adr/0540-player-movement-in-vanilla-physics.md)).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::traces::{Blocks, Trace, names};
use orewyn_vanilla::physics::VanillaPhysics;
use orewyn_world::physics::{Build, Mover, Physics};

fn physics() -> VanillaPhysics {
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
    let mut body = Mover::at(Build::PLAYER, trace.start);
    body.glider = trace.elytra;
    body.flying = trace.fly;
    for (tick, (steering, vanilla)) in trace.steering.iter().zip(&trace.moves).enumerate() {
        [body.yaw, body.pitch] = steering.rot;
        physics.tick(&blocks, &mut body, steering.keys);
        let got = (
            body.pos,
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

#[test]
fn every_recorded_course_is_walked_as_vanilla_walks_it() {
    let physics = physics();
    let wrong: Vec<String> = names()
        .iter()
        .filter_map(|name| differs(&physics, name))
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
