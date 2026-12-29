//! Gathering nectar, as vanilla does: to the nearest flower, and after 400 ticks at it the nectar
//! is gathered.
//!
//! `ponytail:` it holds still at the flower, where vanilla's hovers about it and hums.
//! Upgrade path: the sound of pollination and the hover offsets.

use orewyn_shared::ai::goals::{Flag, Flags, Goal, reduced_tick_delay};

use super::{Body, CLOSE, Wanted};

/// The ticks at the flower after which it has its nectar.
const LONG_ENOUGH: u32 = 400;
/// The ticks after which it gives a flower up.
const TOO_LONG: u32 = 600;
/// The ticks before it looks at a flower again after it gave one up.
const REST: u32 = 200;
/// How close to the place above the flower it must be to gather.
const NEAR: f64 = 1.0;
/// How fast it flies the last bit, as vanilla does.
const LAST_BIT: f32 = 0.35;
/// How far above the bottom of the flower's block it hovers.
const ABOVE: f64 = 0.6;

#[derive(Default)]
pub(super) struct Pollinate {
    rest: u32,
    ticks: u32,
    gathered: u32,
}

fn wants(body: &Body) -> bool {
    !body.hive.nectar && !body.hive.homeward && body.hive.flower.is_some()
}

impl Goal<Body> for Pollinate {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move])
    }

    fn can_use(&mut self, body: &mut Body) -> bool {
        if self.rest > 0 {
            self.rest -= 1;
            return false;
        }
        wants(body)
    }

    fn can_continue(&mut self, body: &mut Body) -> bool {
        wants(body) && self.ticks < reduced_tick_delay(TOO_LONG)
    }

    fn start(&mut self, _: &mut Body) {
        (self.ticks, self.gathered) = (0, 0);
    }

    fn stop(&mut self, body: &mut Body) {
        self.rest = reduced_tick_delay(REST);
        body.wanted = Some(Wanted::Stay);
    }

    fn tick(&mut self, body: &mut Body) {
        let Some([x, y, z]) = body.hive.flower else {
            return;
        };
        self.ticks += 1;
        let at = [f64::from(x) + 0.5, f64::from(y) + ABOVE, f64::from(z) + 0.5];
        if body.distance_sq(at) <= NEAR * NEAR {
            self.gathered += 1;
            body.wanted = Some(Wanted::Stay);
        } else if body.distance_sq(at) <= CLOSE * CLOSE {
            body.wanted = Some(Wanted::Straight(at, LAST_BIT));
        } else {
            body.wanted = Some(Wanted::Follow(at, 1.2));
        }
        if self.gathered >= reduced_tick_delay(LONG_ENOUGH) {
            body.hive.gathered = true;
            body.hive.nectar = true;
        }
    }
}
