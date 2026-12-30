//! Following food, as vanilla does: the nearest player within the `tempt_range` attribute who holds
//! it in a hand, up to 2.5 blocks.

use orewyn_shared::ai::goals::{Flag, Flags, Goal, reduced_tick_delay};
use orewyn_shared::world::mobs::MobPlayer;

use super::{Body, Wanted};

/// The `tempt_range` attribute.
const RANGE: f64 = 10.0;
const STOP_DISTANCE: f64 = 2.5;
/// The ticks before it follows again after it stopped.
const CALM_DOWN: u32 = 100;

pub(super) struct Tempt {
    food: &'static [&'static str],
    speed: f32,
    calm_down: u32,
    who: Option<u128>,
}

impl Tempt {
    pub(super) const fn new(food: &'static [&'static str], speed: f32) -> Self {
        Self {
            food,
            speed,
            calm_down: 0,
            who: None,
        }
    }

    fn tempts(&self, player: &MobPlayer) -> bool {
        let held = player.held.iter().flatten();
        held.into_iter().any(|h| self.food.contains(&h.as_str()))
    }
}

impl Goal<Body> for Tempt {
    fn flags(&self) -> Flags {
        Flags::of(&[Flag::Move, Flag::Look])
    }

    fn can_use(&mut self, body: &mut Body) -> bool {
        if self.calm_down > 0 {
            self.calm_down -= 1;
            return false;
        }
        self.who = body.nearest(RANGE, |p| self.tempts(p)).map(|p| p.id);
        self.who.is_some()
    }

    fn stop(&mut self, body: &mut Body) {
        self.who = None;
        body.wanted = Some(Wanted::Stay);
        body.look = None;
        self.calm_down = reduced_tick_delay(CALM_DOWN);
    }

    fn tick(&mut self, body: &mut Body) {
        let Some(player) = self.who.and_then(|id| body.player(id)) else {
            return;
        };
        let (feet, eye_y) = (player.feet, player.eye_y);
        body.look = Some([feet.x, eye_y, feet.z]);
        body.wanted = Some(
            if body.distance_sq(feet.into()) < STOP_DISTANCE * STOP_DISTANCE {
                Wanted::Stay
            } else {
                Wanted::Follow(feet.into(), self.speed)
            },
        );
    }
}
