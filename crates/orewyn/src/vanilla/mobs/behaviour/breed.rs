//! Having a baby, as `BreedGoal` of 26.4.1: an animal in love walks to the nearest peer in
//! love within 8 blocks, and after 60 ticks together they have one.

use orewyn_shared::ai::goals::{Flag, Flags, Goal, reduced_tick_delay};

use super::{Body, Wanted};

const RANGE: f64 = 8.0;
/// How near the partner must be, and for how long.
const NEAR: f64 = 3.0;
const TOGETHER: u32 = 60;

pub(super) struct Breed {
    speed: f32,
    partner: Option<u128>,
    time: u32,
}

impl Breed {
    pub(super) const fn new(speed: f32) -> Self {
        Self {
            speed,
            partner: None,
            time: 0,
        }
    }
}

impl Goal<Body> for Breed {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn can_use(&mut self, body: &mut Body) -> bool {
        if !body.in_love {
            return false;
        }
        let near = body.nearest_peer(|p| p.in_love && body.distance_sq(p.feet) <= RANGE * RANGE);
        self.partner = near.map(|p| p.id);
        self.partner.is_some()
    }

    fn can_continue(&mut self, body: &mut Body) -> bool {
        let partner = self.partner.and_then(|id| body.peer(id));
        body.in_love
            && partner.is_some_and(|p| p.in_love)
            && self.time < reduced_tick_delay(TOGETHER)
    }

    fn stop(&mut self, body: &mut Body) {
        (self.partner, self.time) = (None, 0);
        body.wanted = Some(Wanted::Stay);
        body.look = None;
    }

    fn tick(&mut self, body: &mut Body) {
        let Some(partner) = self.partner.and_then(|id| body.peer(id)).copied() else {
            return;
        };
        body.look = Some(partner.feet);
        body.wanted = Some(Wanted::Follow(partner.feet, self.speed));
        self.time += 1;
        if self.time >= reduced_tick_delay(TOGETHER) && body.distance_sq(partner.feet) < NEAR * NEAR
        {
            body.mate = Some(partner.id);
        }
    }
}
