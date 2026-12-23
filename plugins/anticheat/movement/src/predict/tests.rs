//! Players that keep to the vanilla rules pass, and each kind of cheat does
//! not. The recorded traces of the real client are in the integration test of
//! `loam-server`; here the client is a few lines of arithmetic.

use alloc::vec::Vec;

use super::attempt::{JUMP, fall};
use super::material::Material;
use super::space::Blocks;
use super::track::{Scene, Track};
use super::{Claim, Space};

const SCENE: Scene = Scene {
    tick: 1,
    late: 0,
    allowance: 0.3,
};

fn claim(pos: [f64; 3]) -> Claim {
    Claim {
        pos,
        rot: [0.0, 0.0],
        wall: false,
    }
}

/// Sends one move a tick, from standing on the floor at x and z = 0.5, and
/// gives how many of them passed.
fn passed(world: &mut Blocks, path: &[[f64; 3]]) -> usize {
    let mut track = Track::new([0.5, 64.0, 0.5], [0.0, 0.0]);
    // The client stands for a moment first.
    track.judge(claim([0.5, 64.0, 0.5]), &SCENE, world);
    track.judge(claim([0.5, 64.0, 0.5]), &SCENE, world);
    for (i, pos) in path.iter().enumerate() {
        let scene = Scene {
            tick: 2 + i as u64,
            ..SCENE
        };
        if track.judge(claim(*pos), &scene, world).is_some() {
            return i;
        }
    }
    path.len()
}

/// A sprint along +z, with a jump whenever it stands.
fn sprint(ticks: usize, jumps: bool, faster: f64) -> Vec<[f64; 3]> {
    let (mut pos, mut vy, mut vz, mut ground) = ([0.5, 64.0, 0.5], fall(0.0), 0.0, true);
    let mut path = Vec::new();
    for _ in 0..ticks {
        let jump = jumps && ground;
        if jump {
            vy = JUMP;
            vz += 0.2;
        }
        vz += 0.98 * if ground { 0.13 } else { 0.026 };
        let friction = if ground { 0.6 * 0.91 } else { 0.91 };
        pos[2] += vz * faster;
        ground = pos[1] + vy <= 64.0;
        pos[1] = (pos[1] + vy).max(64.0);
        vy = fall(if ground { 0.0 } else { vy });
        vz *= friction;
        path.push(pos);
    }
    path
}

fn still(ticks: usize, y: impl Fn(f64) -> f64) -> Vec<[f64; 3]> {
    (1..=ticks)
        .map(|i| [0.5, y(f64::from(u32::try_from(i).unwrap())), 0.5])
        .collect()
}

#[test]
fn a_sprint_and_a_sprint_jump_pass() {
    let mut world = Blocks::floor("minecraft:stone");
    for jumps in [false, true] {
        assert_eq!(passed(&mut world, &sprint(100, jumps, 1.0)), 100);
    }
}

#[test]
fn a_sprint_that_is_a_tenth_too_fast_does_not() {
    let mut world = Blocks::floor("minecraft:stone");
    for jumps in [false, true] {
        let n = passed(&mut world, &sprint(100, jumps, 1.1));
        assert!(n < 60, "{jumps}: {n}");
    }
}

#[test]
fn a_hover_and_a_climb_through_the_air_do_not_pass() {
    let mut world = Blocks::floor("minecraft:stone");
    let up = |y: f64| 64.0 + (y * 0.1).min(1.0);
    assert!(passed(&mut world, &still(40, up)) < 5);
    // A legal jump that stops at its top.
    let mut path = sprint(6, true, 0.0);
    let top = path.last().unwrap()[1];
    path.extend(still(40, |_| top));
    assert!(passed(&mut world, &path) < 12);
}

#[test]
fn a_jump_that_is_too_high_does_not_pass() {
    let mut world = Blocks::floor("minecraft:stone");
    assert_eq!(passed(&mut world, &[[0.5, 64.42, 0.5]]), 1);
    assert_eq!(passed(&mut world, &[[0.5, 64.9, 0.5]]), 0);
}

/// The host refuses to collide a box over a great distance, so no such
/// question may reach it, or one packet would turn the prediction off.
#[test]
fn a_move_across_the_world_is_refused_without_a_question_to_the_host() {
    let mut world = Blocks::floor("minecraft:stone");
    world.longest = 10.0;
    assert_eq!(passed(&mut world, &[[1e7, 64.0, 0.5]]), 0);
}

#[test]
fn a_walk_over_water_does_not_pass() {
    let mut world = Blocks::floor("minecraft:stone");
    for z in 2..40 {
        for x in -8..40 {
            world.solid.remove(&[x, 63, z]);
            world
                .open
                .insert([x, 63, z], Material::of("minecraft:water[level=0]"));
        }
    }
    let n = passed(&mut world, &sprint(60, false, 1.0));
    assert!((5..20).contains(&n), "{n}");
}

#[test]
fn a_ladder_is_climbed_and_a_wall_is_not() {
    let mut world = Blocks::floor("minecraft:stone");
    let up = |i: f64| 64.0 + JUMP + (i - 1.0) * 0.117_6;
    assert!(passed(&mut world, &still(30, up)) < 6);
    for y in 64..70 {
        world.open.insert(
            [0, y, 0],
            Material::of("minecraft:ladder[facing=north,waterlogged=false]"),
        );
    }
    assert_eq!(passed(&mut world, &still(30, up)), 30);
}

#[test]
fn a_block_that_goes_away_is_forgiven_for_a_round_trip() {
    let mut world = Blocks::floor("minecraft:stone");
    let mut track = Track::new([0.5, 64.0, 0.5], [0.0, 0.0]);
    let scene = Scene { late: 5, ..SCENE };
    for i in 0..4 {
        let at = claim([0.5, 64.0, 0.5 + f64::from(i) * 0.05]);
        assert_eq!(track.judge(at, &scene, &mut world), None);
    }
    world.solid.clear();
    let mut stood = 0;
    while track
        .judge(claim([0.5, 64.0, 0.65]), &scene, &mut world)
        .is_none()
    {
        stood += 1;
    }
    assert!((6..=12).contains(&stood), "{stood}");
}

#[test]
fn a_block_that_the_client_placed_in_the_same_tick_counts_a_tick_later() {
    let mut world = Blocks::floor("minecraft:stone");
    let mut track = Track::new([0.5, 64.0, 0.5], [0.0, 0.0]);
    let at = |tick| Scene { tick, ..SCENE };
    track.judge(claim([0.5, 64.0, 0.5]), &SCENE, &mut world);
    track.judge(claim([0.5, 64.0, 0.5]), &SCENE, &mut world);
    let mut fell = Vec::new();
    let (mut y, mut v) = (64.0, JUMP);
    while y + v > 65.0 || v > 0.0 {
        y += v;
        v = fall(v);
        fell.push(y);
    }
    // It lands on a block that the instance has only in the next tick.
    fell.push(65.0);
    for (i, y) in fell.iter().enumerate() {
        let got = track.judge(claim([0.5, *y, 0.5]), &at(2 + i as u64), &mut world);
        assert_eq!(got, None, "{i}");
    }
    world.solid.insert([0, 64, 0], Material::PLAIN);
    for (i, y) in [65.0 + JUMP, 65.0 + JUMP + fall(JUMP)].iter().enumerate() {
        let got = track.judge(claim([0.5, *y, 0.5]), &at(50 + i as u64), &mut world);
        assert_eq!(got, None, "{i}");
    }
}

#[test]
fn an_unloaded_chunk_judges_nothing() {
    struct Nothing;
    impl Space for Nothing {
        fn collide(&mut self, _: &[super::Push]) -> Option<Vec<[f64; 3]>> {
            None
        }
        fn materials(&mut self, _: &[[i32; 3]]) -> Option<Vec<Material>> {
            None
        }
        fn gliding(&mut self) -> bool {
            false
        }
        fn crowd(&mut self) -> u8 {
            0
        }
    }
    let mut track = Track::new([0.5, 64.0, 0.5], [0.0, 0.0]);
    assert_eq!(
        track.judge(claim([9.5, 90.0, 0.5]), &SCENE, &mut Nothing),
        None
    );
}
