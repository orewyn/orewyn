//! Going home, as vanilla does: with nectar, at night, in rain, or after three minutes without
//! nectar, to the nearest hive with room.
//!
//! `ponytail:` it remembers no hive beyond its last look, and no list of hives that it
//! cannot reach. Upgrade path: `hive_pos` of the mob and vanilla's blacklist.

use orewyn_shared::ai::goals::{Flag, Flags, Goal};

use super::{Body, CLOSE, Wanted};

/// The ticks without nectar after which it goes home anyway.
const TIRED: u32 = 3_600;
/// How close to the entrance it goes in.
const ENTER: f64 = 1.2;

pub(super) struct Home;

fn wants(body: &Body) -> bool {
    let hive = &body.hive;
    hive.home.is_some() && (hive.nectar || hive.homeward || hive.without_nectar > TIRED)
}

impl Goal<Body> for Home {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, body: &mut Body) -> bool {
        wants(body)
    }

    fn stop(&mut self, body: &mut Body) {
        body.wanted = Some(Wanted::Stay);
    }

    fn tick(&mut self, body: &mut Body) {
        let Some(home) = body.hive.home else {
            return;
        };
        let [x, y, z] = <[i32; 3]>::from(home.door).map(f64::from);
        let door = [x + 0.5, y + 0.2, z + 0.5];
        if body.distance_sq(door) <= ENTER * ENTER {
            body.hive.enter = Some(home.hive.into());
            body.hive.home = None;
        } else if body.distance_sq(door) <= CLOSE * CLOSE {
            body.wanted = Some(Wanted::Straight(door, 1.0));
        } else {
            body.wanted = Some(Wanted::Follow(door, 1.0));
        }
    }
}
