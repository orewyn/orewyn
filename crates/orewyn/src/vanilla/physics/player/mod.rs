//! One tick of a player: the client's `aiStep` with `Player.tick` around it.
//! Other living entities share it, without what only a player does
//! ([ADR 0540](../../../../docs/adr/0540-player-movement-in-vanilla-physics.md)).
//!
//! `ponytail:` no status effects, attributes of items, boats or other
//! entities, and a move of more than a block a tick skips the blocks in the
//! middle of it. Upgrade path: each gets a recorded course when the instance
//! has it.

mod effects;
mod fluids;
mod living;
mod math;
mod moving;
mod travel;

use orewyn_shared::world::physics::{Aabb, BlockReader, Keys, Mover, Pose};

use self::effects::Cold;
use self::fluids::Wet;
use crate::vanilla::physics::VanillaPhysics;
use crate::vanilla::physics::block::Kind;
use crate::vanilla::physics::collide::Who;

/// What the abilities of a player say about flying.
const FLY_SPEED: f32 = 0.05;

/// A body in its blocks, during one tick.
pub(in crate::vanilla::physics) struct Step<'a> {
    pub physics: &'a VanillaPhysics,
    pub blocks: &'a dyn BlockReader,
    pub body: &'a mut Mover,
    pub wet: Wet,
    /// The straight parts of this tick's move: from, to and what was wanted.
    pub moved: Vec<([f64; 3], [f64; 3], [f64; 3])>,
    pub cold: Cold,
}

/// The height and the eye height of a pose.
pub(super) fn size(body: &Mover, pose: Pose) -> (f32, f32) {
    let [standing, crouching, flat] = body.build.heights;
    let [up, low, down] = body.build.eyes;
    match pose {
        Pose::Standing => (standing, up),
        Pose::Crouching => (crouching, low),
        Pose::Flat => (flat, down),
    }
}

impl Step<'_> {
    pub(super) fn who(&self) -> Who {
        Who {
            bottom: self.body.pos[1],
            descending: self.body.keys.sneak,
            fall: self.body.fall,
        }
    }

    pub(super) fn bounds_in(&self, pose: Pose) -> Aabb {
        let width = f64::from(self.body.build.width);
        let height = f64::from(size(self.body, pose).0);
        Aabb::of_entity(self.body.pos, width, height)
    }

    pub(super) fn bounds(&self) -> Aabb {
        self.bounds_in(self.body.pose)
    }

    /// The block that the feet are in.
    pub(super) fn feet(&self) -> [i32; 3] {
        self.body.pos.map(math::floor)
    }

    fn fits(&self, pose: Pose) -> bool {
        let body = self.bounds_in(pose).shrunk(1.0e-7);
        self.physics
            .no_collision(self.blocks, body, Some(self.who()))
    }

    pub(super) fn climbing(&self) -> bool {
        let [x, y, z] = self.feet();
        let state = self.blocks.block(x, y, z);
        let here = self.physics.traits_of(state);
        if here.climbable {
            // A glider passes through vines.
            return !(self.body.gliding && here.kind != Kind::Ladder);
        }
        let below = self.physics.traits_of(self.blocks.block(x, y - 1, z));
        matches!(here.kind, Kind::Trapdoor { open: true })
            && below.kind == Kind::Ladder
            && below.facing == here.facing
    }

    /// The sneaking and sprinting of the client, and what jump and sneak do
    /// beyond a jump.
    fn steer(&mut self, keys: Keys, before: Keys) {
        let swimming = self.body.swimming && !self.body.flying;
        self.body.crouching = !self.body.flying
            && !swimming
            && self.fits(Pose::Crouching)
            && (before.sneak || !self.fits(Pose::Standing));
        let ahead = keys.forward && !keys.back;
        let crawling = self.body.pose == Pose::Flat && !self.wet.in_water();
        let slow = (self.body.crouching || crawling) && !self.wet.eyes_in_water;
        if ahead && keys.sprint && !keys.use_item && !slow && !self.body.gliding {
            self.body.sprinting = true;
        }
        let swims = swimming && self.wet.in_water();
        let stopped = !swims && self.body.wall && !self.body.grazed;
        if !ahead || keys.use_item || stopped {
            self.body.sprinting = false;
        }
        if keys.jump && !before.jump && !self.climbing() {
            let may = !self.body.flying && !self.body.on_ground && self.body.glider;
            self.body.gliding |= may && !self.wet.in_liquid();
        }
        if self.wet.in_water() && keys.sneak && !self.body.flying {
            self.body.velocity[1] -= f64::from(0.04_f32);
        }
        if self.body.flying && keys.jump != keys.sneak {
            let way: f32 = if keys.jump { 1.0 } else { -1.0 };
            self.body.velocity[1] += f64::from(way * FLY_SPEED * 3.0);
        }
    }

    /// The sideways and forward input that the held keys make.
    fn input(&self, keys: Keys) -> [f32; 2] {
        if let Some(drive) = self.body.drive {
            return [drive.side, drive.ahead];
        }
        let axis = |plus: bool, minus: bool| f32::from(u8::from(plus)) - f32::from(u8::from(minus));
        let (side, ahead) = (axis(keys.left, keys.right), axis(keys.forward, keys.back));
        if side == 0.0 && ahead == 0.0 {
            return [0.0; 2];
        }
        let mut length = 0.98_f32;
        if keys.use_item {
            length *= 0.2;
        }
        if self.body.crouching || (self.body.pose == Pose::Flat && !self.wet.in_water()) {
            length *= 0.3;
        }
        // Two keys reach the corner of the square of inputs, up to the length of 1.
        #[expect(clippy::cast_possible_truncation, reason = "as Java casts")]
        let pressed = f64::from(side * side + ahead * ahead).sqrt() as f32;
        let length = (length * pressed).min(1.0);
        [side / pressed * length, ahead / pressed * length]
    }

    fn jump_or_swim(&mut self, keys: Keys) {
        if !keys.jump || self.body.flying {
            self.body.jump_delay = 0;
            return;
        }
        let eyes = size(self.body, self.body.pose).1;
        let threshold = match (self.body.on_ground, eyes < 0.4) {
            (true, false) => 0.4,
            _ => 0.0,
        };
        if self.wet.deeper_than(threshold) {
            // `Mob.jumpInLiquid`: only a player or a mob that floats swims up softly.
            let sinks = self.body.drive.is_some_and(|d| !d.floats);
            self.body.velocity[1] += if sinks { 0.3 } else { f64::from(0.04_f32) };
        } else if self.body.on_ground && self.body.jump_delay == 0 {
            self.jump();
            self.body.jump_delay = 10;
        }
    }

    /// `aiStep`: what is left of the speed, the keys, and the move.
    fn advance(&mut self, keys: Keys) {
        self.body.jump_delay = self.body.jump_delay.saturating_sub(1);
        let [x, y, z] = self.body.velocity;
        // A player stops when the whole horizontal speed is small, others axis by axis.
        let still = x * x + z * z < 9.0e-6;
        let small = |v: f64| {
            if self.body.drive.is_some() {
                v.abs() < 0.003
            } else {
                still
            }
        };
        self.body.velocity = [
            if small(x) { 0.0 } else { x },
            if y.abs() < 0.003 { 0.0 } else { y },
            if small(z) { 0.0 } else { z },
        ];
        let input = self.input(keys);
        self.jump_or_swim(keys);
        if self.body.gliding {
            if self.body.velocity[1] > -0.5 && self.body.fall > 1.0 {
                self.body.fall = 1.0;
            }
            self.body.gliding = !self.body.on_ground && !self.body.flying && self.body.glider;
        }
        self.travel(input);
        self.effects();
    }

    fn update_swimming(&mut self) {
        let [x, y, z] = self.feet();
        let here = self.physics.traits_of(self.blocks.block(x, y, z)).fluid;
        let water_here = here.is_some_and(|f| !f.lava);
        self.body.swimming = !self.body.flying
            && self.body.sprinting
            && if self.body.swimming {
                self.wet.in_water()
            } else {
                self.wet.eyes_in_water && water_here
            };
    }

    fn update_pose(&mut self, keys: Keys) {
        if !self.fits(Pose::Flat) {
            return;
        }
        let wanted = if self.body.swimming || self.body.gliding {
            Pose::Flat
        } else if keys.sneak && !self.body.flying {
            Pose::Crouching
        } else {
            Pose::Standing
        };
        self.body.pose = if self.fits(wanted) {
            wanted
        } else if self.fits(Pose::Crouching) {
            Pose::Crouching
        } else {
            Pose::Flat
        };
    }

    fn tick(&mut self, keys: Keys) {
        let before = std::mem::replace(&mut self.body.keys, keys);
        self.body.in_powder_snow = false;
        self.soak();
        self.update_swimming();
        self.steer(keys, before);
        self.advance(keys);
        self.freeze();
        self.body.flying &= !self.body.on_ground;
        self.update_pose(keys);
    }
}

impl VanillaPhysics {
    pub(super) fn player_tick(&self, blocks: &dyn BlockReader, body: &mut Mover, keys: Keys) {
        self.step(blocks, body).tick(keys);
    }
}
