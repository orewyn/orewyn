//! The blocks stop the body, hold it at edges, bounce it and slow it.

use orewyn_shared::world::BlockPos;
use orewyn_shared::world::physics::{Aabb, Pose};

use super::Step;
use super::math::{add, cos, length_squared, sin, times};
use crate::vanilla::physics::block::{Inside, Kind, Traits};
use crate::vanilla::physics::collide::floor;

impl Step<'_> {
    pub(in crate::physics::player) fn traits(&self, [x, y, z]: [i32; 3]) -> Traits {
        self.physics.traits_of(self.blocks.block(x, y, z))
    }

    /// The block `below` under the feet, or the one that holds the body up.
    pub(super) fn under(&self, below: f32) -> [i32; 3] {
        let y = floor(self.body.pos.y - f64::from(below));
        let Some([sx, sy, sz]) = self.body.support.map(<[i32; 3]>::from) else {
            let [x, _, z] = self.feet();
            return [x, y, z];
        };
        match self.traits([sx, sy, sz]).kind {
            Kind::Tall { fence } if !fence || below <= 0.5 => [sx, sy, sz],
            _ => [sx, y, sz],
        }
    }

    pub(super) fn friction(&self) -> f32 {
        self.traits(self.under(0.500_001)).factors[0]
    }

    pub(super) fn jump_factor(&self) -> f32 {
        let here = self.traits(self.feet()).factors[2];
        #[expect(clippy::float_cmp, reason = "the factor of a usual block")]
        let usual = here == 1.0;
        if usual {
            self.traits(self.under(0.500_001)).factors[2]
        } else {
            here
        }
    }

    fn speed_factor(&self) -> f32 {
        if self.body.flying || self.body.gliding {
            return 1.0;
        }
        let here = self.traits(self.feet());
        let water = here.fluid.is_some_and(|f| !f.lava) && here.kind == Kind::Plain;
        let water = water || matches!(here.inside, Inside::Bubbles { .. });
        #[expect(clippy::float_cmp, reason = "the factor of a usual block")]
        let usual = here.factors[1] == 1.0;
        if usual && !water {
            self.traits(self.under(0.500_001)).factors[1]
        } else {
            here.factors[1]
        }
    }

    pub(super) fn on_scaffolding(&self) -> bool {
        matches!(self.traits(self.feet()).kind, Kind::Scaffolding { .. })
    }

    /// Whether the body could drop at least `height` from a step aside.
    fn can_fall(&self, x: f64, z: f64, height: f64) -> bool {
        let b = self.bounds();
        let area = Aabb {
            min: [
                b.min.x + 1.0e-7 + x,
                b.min.y - height - 1.0e-7,
                b.min.z + 1.0e-7 + z,
            ]
            .into(),
            max: [b.max.x - 1.0e-7 + x, b.min.y, b.max.z - 1.0e-7 + z].into(),
        };
        self.physics
            .no_collision(self.blocks, area, Some(self.who()))
    }

    /// Sneaking stops at an edge.
    fn back_off(&self, [mut x, y, mut z]: [f64; 3]) -> [f64; 3] {
        let step = f64::from(self.body.build.step);
        let grounded = self.body.on_ground
            || self.body.fall < step && !self.can_fall(0.0, 0.0, step - self.body.fall);
        if self.body.flying || y > 0.0 || !self.body.keys.sneak || !grounded {
            return [x, y, z];
        }
        let nearer = |v: f64| {
            if v.abs() <= 0.05 {
                0.0
            } else {
                v - 0.05_f64.copysign(v)
            }
        };
        while x != 0.0 && self.can_fall(x, 0.0, step) {
            x = nearer(x);
        }
        while z != 0.0 && self.can_fall(0.0, z, step) {
            z = nearer(z);
        }
        while x != 0.0 && z != 0.0 && self.can_fall(x, z, step) {
            (x, z) = (nearer(x), nearer(z));
        }
        [x, y, z]
    }

    /// The block whose box under the feet is nearest, which holds the body up.
    fn supporting(&self, area: Aabb) -> Option<BlockPos> {
        let feet = <[f64; 3]>::from(self.body.pos);
        let from_centre = |p: [i32; 3]| {
            let d = [0, 1, 2].map(|a| f64::from(p[a]) + 0.5 - feet[a]);
            length_squared(d)
        };
        // A tie goes to the larger position: by y, then z, then x.
        let order = |p: [i32; 3]| (p[1], p[2], p[0]);
        let nearer = |a: [i32; 3], b: [i32; 3]| {
            let by_distance = from_centre(a).total_cmp(&from_centre(b));
            by_distance.then_with(|| order(b).cmp(&order(a))).is_lt()
        };
        let mut found: Option<BlockPos> = None;
        self.physics
            .around(self.blocks, area, Some(self.who()), |at, shape, origin| {
                if shape
                    .iter()
                    .any(|b| b.moved(origin.into()).intersects(&area))
                    && found.is_none_or(|best| nearer(at, best.into()))
                {
                    found = Some(at.into());
                }
            });
        found
    }

    fn find_support(&mut self, moved: [f64; 3]) {
        if !self.body.on_ground {
            self.body.unsupported = false;
            self.body.support = None;
            return;
        }
        let b = self.bounds();
        let area = Aabb {
            min: [b.min.x, b.min.y - 1.0e-6, b.min.z].into(),
            max: [b.max.x, b.min.y, b.max.z].into(),
        };
        let found = self.supporting(area);
        self.body.support = if found.is_some() || self.body.unsupported {
            found
        } else {
            self.supporting(area.moved([-moved[0], 0.0, -moved[2]].into()))
        };
        self.body.unsupported = self.body.support.is_none();
    }

    /// A wall that the player only grazes does not end its sprint: 8 degrees.
    fn grazes(input_turn: [f64; 3], moved: [f64; 3]) -> bool {
        let flat = [moved[0], 0.0, moved[2]];
        let lengths = length_squared(input_turn).sqrt() * length_squared(flat).sqrt();
        let dot = input_turn[0] * flat[0] + input_turn[2] * flat[2];
        lengths > f64::from(1.0e-5_f32) && dot / lengths > 8.0_f64.to_radians().cos()
    }

    /// The direction that the movement keys point in.
    fn wish(&self) -> [f64; 3] {
        let keys = self.body.keys;
        let axis = |plus: bool, minus: bool| f64::from(u8::from(plus)) - f64::from(u8::from(minus));
        let (x, z) = (axis(keys.left, keys.right), axis(keys.forward, keys.back));
        let turn = -f64::from(self.body.yaw).to_radians();
        #[expect(clippy::cast_possible_truncation, reason = "as Java casts")]
        let turn = turn as f32;
        let (s, c) = (f64::from(sin(turn)), f64::from(cos(turn)));
        [x * c + z * s, 0.0, z * c - x * s]
    }

    /// The ground, a wall or a ceiling stops the speed, or throws it back.
    fn bounce(&mut self, under: Traits, stopped: [bool; 3], moved: [f64; 3]) {
        let mut v = <[f64; 3]>::from(self.body.velocity);
        for axis in [0, 2] {
            if stopped[axis] {
                v[axis] = -v[axis] * 0.0;
            }
        }
        if stopped[1] {
            let fell = self.body.velocity.y;
            let springs = fell < 0.0
                && -fell > super::travel::GRAVITY
                && !self.body.keys.sneak
                && under.kind != Kind::Honey;
            let give = if springs {
                f64::from(under.factors[3])
            } else {
                0.0
            };
            v[1] = if give > 0.0 {
                let part = moved[1] / fell;
                let drag = 1.0 + part * (f64::from(0.98_f32) - 1.0);
                (part * super::travel::GRAVITY - fell) * drag * give
            } else {
                0.0
            };
        }
        self.body.velocity = v.into();
    }

    /// `move(MoverType.SELF, wanted)`.
    pub(super) fn shift(&mut self, mut wanted: [f64; 3]) {
        if let Some(stuck) = self.body.stuck.take() {
            wanted = times(wanted, stuck.into());
            self.body.velocity = [0.0; 3].into();
        }
        wanted = self.back_off(wanted);
        let moved = if length_squared(wanted) == 0.0 {
            wanted
        } else {
            let ground = (self.body.on_ground, Some(self.who()));
            let step = self.body.build.step;
            self.physics
                .walk(self.blocks, self.bounds(), wanted, step, ground)
        };
        let length = length_squared(moved);
        if length > 1.0e-7 || length_squared(wanted) - length < 1.0e-7 {
            let from = self.body.pos;
            self.body.pos = add(from.into(), moved).into();
            self.moved.push((from.into(), self.body.pos.into(), wanted));
        }
        let differs = |a: usize| (wanted[a] - moved[a]).abs() >= f64::from(1.0e-5_f32);
        #[expect(clippy::float_cmp, reason = "vanilla compares them exactly")]
        let vertical = wanted[1] != moved[1];
        let stopped = [differs(0), vertical && wanted[1] != 0.0, differs(2)];
        self.body.wall = stopped[0] || stopped[2];
        self.body.on_ground = vertical && wanted[1] < 0.0;
        self.find_support(moved);
        self.body.grazed = self.body.wall && Self::grazes(self.wish(), moved);
        if stopped != [false; 3] {
            let under = self.traits(self.under(0.2));
            self.bounce(under, stopped, moved);
        }
        let slow = f64::from(self.speed_factor());
        self.body.velocity = times(self.body.velocity.into(), [slow, 1.0, slow]).into();
    }

    /// The box of the body with its feet at `at`.
    pub(super) fn bounds_at(&self, at: [f64; 3], pose: Pose) -> Aabb {
        let width = f64::from(self.body.build.width);
        Aabb::of_entity(at.into(), width, f64::from(super::size(self.body, pose).0))
    }
}
