//! Regions at the kernel: positions in, region keys out.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::kernel::common;

use common::{parts_full, request};
use orewyn::kernel::EventSettings;
use orewyn::kernel::replay::Stepper;
use orewyn::model::{
    Acted, ClientAction, EdgeLink, Fed, Input, Movement, PlayerProfile, RegionKey, WorldSet,
};
use uuid::Uuid;

struct Rig {
    stepper: Stepper,
    link: EdgeLink,
    held: Vec<Fed>,
}

fn rig(split_delay: u64) -> Rig {
    let (mut parts, link) = parts_full(
        Vec::new(),
        Vec::new(),
        WorldSet::default(),
        3,
        EventSettings::default(),
    );
    parts.config.split_delay = split_delay;
    Rig {
        stepper: Stepper::new(parts, true),
        link,
        held: Vec::new(),
    }
}

fn who(n: u8) -> Uuid {
    Uuid::from_u128(u128::from(n) + 1)
}

impl Rig {
    fn join(&mut self, n: u8) {
        let fed = self.link.feed(Input::Joined {
            profile: PlayerProfile {
                uuid: who(n),
                name: format!("p{n}"),
            },
            connection: request().connection,
            saved: None,
        });
        self.held.push(fed);
    }

    fn go(&mut self, n: u8, x: f64, z: f64) {
        self.link.acted(go(who(n), [x, 64.0, z]));
    }

    fn tick(&mut self, times: u32) {
        for _ in 0..times {
            self.stepper.step().unwrap();
        }
    }

    fn key(&self, n: u8) -> RegionKey {
        self.stepper.region_of(who(n)).unwrap().1
    }
}

#[test]
fn two_players_far_apart_have_two_keys_and_near_players_one() {
    let mut r = rig(600);
    r.join(1);
    r.join(2);
    r.tick(1);
    // Both joined at the spawn point: one region.
    assert_eq!(r.key(1), r.key(2));
    r.go(2, 5000.0, 5000.0);
    r.tick(1);
    assert_ne!(r.key(1), r.key(2));
    assert_eq!(r.key(1), RegionKey(1), "the old region keeps its key");
    // Player 2 flies back next to player 1: from this tick, one key.
    r.go(2, 100.0, 100.0);
    r.tick(1);
    assert_eq!(r.key(1), r.key(2));
}

/// Moves a player along the x axis in steps of 64 blocks, one step a tick,
/// as a client flying in spectator mode does.
fn fly(r: &mut Rig, n: u8, from: f64, to: f64) {
    let step = if to > from { 64.0 } else { -64.0 };
    let mut x = from;
    while (to - x) * step > 0.0 {
        x += step;
        r.go(n, x.clamp(from.min(to), from.max(to)), 0.0);
        r.tick(1);
    }
}

#[test]
fn a_split_waits_for_the_delay() {
    let mut r = rig(10);
    r.join(1);
    r.join(2);
    r.tick(1);
    // The footprint of player 2 stops touching that of player 1 at the 5th
    // step (x = 320.5), so the gap starts there and lasts 10 ticks.
    let mut step = 0;
    while r.key(1) == r.key(2) {
        step += 1;
        assert!(step <= 20, "the region never split");
        r.go(2, 0.5 + 64.0 * f64::from(step), 0.0);
        r.tick(1);
    }
    assert_eq!(step, 15, "the gap began at step 5 and the delay is 10");
    assert_eq!(
        r.key(1),
        RegionKey(1),
        "the group of the lowest section keeps the key"
    );
}

#[test]
fn a_return_in_time_keeps_the_region_whole() {
    let mut r = rig(40);
    r.join(1);
    r.join(2);
    r.tick(1);
    fly(&mut r, 2, 0.5, 700.0);
    r.tick(5);
    fly(&mut r, 2, 700.0, 100.0);
    r.tick(60);
    assert_eq!(r.key(1), r.key(2));
    assert_eq!(r.key(1), RegionKey(1));
}

#[test]
fn a_player_on_the_buffer_edge_back_and_forth_causes_no_split() {
    let mut r = rig(20);
    r.join(1);
    r.join(2);
    r.tick(1);
    fly(&mut r, 2, 0.5, 250.0);
    let split = |r: &Rig| r.key(1) != r.key(2);
    for i in 0..200 {
        // The footprint of player 2 touches that of player 1 at x = 250 and
        // does not at x = 330.
        r.go(2, if i % 2 == 0 { 330.0 } else { 250.0 }, 0.0);
        r.tick(1);
        assert!(!split(&r), "split at step {i}");
    }
}

#[test]
fn the_same_scenario_gives_the_same_keys() {
    let run = || {
        let mut r = rig(3);
        r.join(1);
        r.join(2);
        r.join(3);
        r.tick(1);
        r.go(2, 3000.0, 0.0);
        r.go(3, -3000.0, 0.0);
        r.tick(6);
        (r.key(1), r.key(2), r.key(3))
    };
    assert_eq!(run(), run());
    let (a, b, c) = run();
    assert!(a != b && b != c && a != c);
}

fn go(uuid: Uuid, at: [f64; 3]) -> Acted {
    let movement = Movement {
        position: Some(at),
        rotation: None,
        on_ground: false,
        horizontal_collision: false,
    };
    Acted::new(uuid, ClientAction::Move(movement)).unwrap()
}
