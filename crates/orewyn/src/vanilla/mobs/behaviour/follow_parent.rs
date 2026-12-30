//! A baby that stays with a grown animal, as vanilla does: the nearest one within 8 blocks, and 4
//! up or down, when it is 3 blocks away or more.

use orewyn_shared::ai::goals::{Goal, reduced_tick_delay};

use super::{Body, Wanted};

const SIDE: f64 = 8.0;
const HEIGHT: f64 = 4.0;
/// The squares of the nearest and farthest distance at which it follows.
const NEAR_SQ: f64 = 9.0;
const FAR_SQ: f64 = 256.0;
/// The ticks between two looks at where the parent went.
const REPATH: u32 = 10;

pub(super) struct FollowParent {
    speed: f32,
    parent: Option<u128>,
    wait: u32,
}

impl FollowParent {
    pub(super) const fn new(speed: f32) -> Self {
        Self {
            speed,
            parent: None,
            wait: 0,
        }
    }
}

impl Goal<Body> for FollowParent {
    fn can_use(&mut self, body: &mut Body) -> bool {
        if !body.baby {
            return false;
        }
        let [x, y, z] = body.feet;
        let parent = body.nearest_peer(|p| {
            let [px, py, pz] = p.feet.into();
            !p.baby && (px - x).abs() <= SIDE && (pz - z).abs() <= SIDE && (py - y).abs() <= HEIGHT
        });
        self.parent = parent
            .filter(|p| body.distance_sq(p.feet.into()) >= NEAR_SQ)
            .map(|p| p.id);
        self.parent.is_some()
    }

    fn can_continue(&mut self, body: &mut Body) -> bool {
        let parent = self.parent.and_then(|id| body.peer(id));
        let far = |d: f64| (NEAR_SQ..=FAR_SQ).contains(&d);
        body.baby && parent.is_some_and(|p| !p.baby && far(body.distance_sq(p.feet.into())))
    }

    fn start(&mut self, _: &mut Body) {
        self.wait = 0;
    }

    fn stop(&mut self, body: &mut Body) {
        self.parent = None;
        body.wanted = Some(Wanted::Stay);
    }

    fn tick(&mut self, body: &mut Body) {
        if self.wait > 0 {
            self.wait -= 1;
            return;
        }
        self.wait = reduced_tick_delay(REPATH);
        if let Some(parent) = self.parent.and_then(|id| body.peer(id)) {
            body.wanted = Some(Wanted::Follow(parent.feet.into(), self.speed));
        }
    }
}
