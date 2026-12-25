//! `travel`: how input, gravity and drag change the speed, in the air, in a
//! fluid and on an elytra.

use super::math::{DEGREE, add, cos, floor, look, sin, times};
use super::{FLY_SPEED, Step, size};

/// The attributes of a player.
pub(super) const GRAVITY: f64 = 0.08;

/// `computeModifiedFriction` without a modifier: as vanilla rounds it.
fn drag(friction: f32) -> f32 {
    (1.0 - (1.0 - friction)).clamp(0.0, 1.0)
}

impl Step<'_> {
    /// The speed of the input of a player in the air.
    fn flying_speed(&self) -> f32 {
        if self.body.drive.is_some() {
            return 0.02;
        }
        match (self.body.flying, self.body.sprinting) {
            (true, true) => FLY_SPEED * 2.0,
            (true, false) => FLY_SPEED,
            (false, true) => 0.025_999_999,
            (false, false) => 0.02,
        }
    }

    /// `moveRelative`: adds the input, turned to the yaw.
    pub(super) fn push(&mut self, speed: f32, [side, ahead]: [f32; 2]) {
        let flight = self.body.flight.filter(|_| !self.body.swims);
        let up = f64::from(flight.unwrap_or(0.0));
        let mut input = [f64::from(side), up, f64::from(ahead)];
        let length: f64 = input.iter().map(|v| v * v).sum();
        if length < 1.0e-7 {
            return;
        }
        if length > 1.0 {
            input = input.map(|v| v / length.sqrt());
        }
        let input = input.map(|v| v * f64::from(speed));
        let turn = self.body.yaw * DEGREE;
        let (s, c) = (f64::from(sin(turn)), f64::from(cos(turn)));
        self.body.velocity = add(
            self.body.velocity,
            [
                input[0] * c - input[2] * s,
                input[1],
                input[2] * c + input[0] * s,
            ],
        );
    }

    pub(super) fn jump(&mut self) {
        let power = self.body.build.jump * self.jump_factor() + self.jump_boost();
        if power <= 1.0e-5 {
            return;
        }
        let v = &mut self.body.velocity;
        v[1] = v[1].max(f64::from(power));
        if self.body.sprinting {
            let turn = self.body.yaw * DEGREE;
            v[0] += f64::from(-sin(turn)) * 0.2;
            v[2] += f64::from(cos(turn)) * 0.2;
        }
    }

    fn air(&mut self, input: [f32; 2]) {
        let friction = if self.body.on_ground {
            drag(self.friction())
        } else {
            1.0
        };
        let speed = if !self.body.on_ground {
            self.flying_speed()
        } else if f64::from(friction) > 0.6 {
            self.speed() * (0.216_000_02 / (friction * friction * friction))
        } else {
            self.speed()
        };
        self.push(speed, input);
        if self.climbing() {
            self.body.fall = 0.0;
            let most = f64::from(0.15_f32);
            let [x, y, z] = self.body.velocity;
            let mut y = y.max(-most);
            if y < 0.0 && self.body.keys.sneak && !self.on_scaffolding() {
                y = 0.0;
            }
            self.body.velocity = [x.clamp(-most, most), y, z.clamp(-most, most)];
        }
        self.shift(self.body.velocity);
        let [x, mut y, z] = self.body.velocity;
        if (self.body.wall || self.body.keys.jump) && self.climbing() {
            y = 0.2;
        }
        // A flying mob has no gravity, and the air slows it up and down as it does across.
        let down = if self.body.flight.is_some() && !self.body.swims {
            self.body.fall = 0.0;
            0.91
        } else {
            y = self.pulled(y);
            0.98
        };
        let across = f64::from(friction * drag(0.91));
        self.body.velocity = [x * across, y * f64::from(drag(down)), z * across];
    }

    /// The pull of a fluid on a body that does not sprint.
    fn settle(&mut self, falling: bool, gravity: f64) {
        if self.body.sprinting {
            return;
        }
        let y = &mut self.body.velocity[1];
        let slow = falling && (*y - 0.005).abs() >= 0.003 && (*y - gravity / 16.0).abs() < 0.003;
        *y = if slow { -0.003 } else { *y - gravity / 16.0 };
    }

    /// Against a wall at the surface, a swimmer hops out.
    fn hop_out(&mut self, from: f64) {
        if !(self.body.keys.jump || self.body.swimming) || !self.body.wall {
            return;
        }
        let [x, y, z] = self.body.velocity;
        let there = self
            .bounds()
            .moved([x, y + f64::from(0.6_f32) - self.body.pos[1] + from, z]);
        if self
            .physics
            .no_collision(self.blocks, there, Some(self.who()))
            && !self.liquid_in(there)
        {
            self.body.velocity[1] = f64::from(0.3_f32);
        }
    }

    fn water(&mut self, input: [f32; 2]) {
        let falling = self.body.velocity[1] <= 0.0;
        let gravity = self.gravity(self.body.velocity[1]);
        let from = self.body.pos[1];
        let slow = self.water_drag();
        self.push(0.02, input);
        self.shift(self.body.velocity);
        if self.body.wall && self.climbing() {
            self.body.velocity[1] = 0.2;
        }
        let drag = [slow, 0.8, slow].map(f64::from);
        self.body.velocity = times(self.body.velocity, drag);
        self.settle(falling, gravity);
        self.hop_out(from);
    }

    fn lava(&mut self, input: [f32; 2]) {
        let falling = self.body.velocity[1] <= 0.0;
        let gravity = self.gravity(self.body.velocity[1]);
        let from = self.body.pos[1];
        self.push(0.02, input);
        self.shift(self.body.velocity);
        let eyes = size(self.body, self.body.pose).1;
        if self
            .wet
            .lava_deeper_than(if eyes < 0.4 { 0.0 } else { 0.4 })
        {
            self.body.velocity = self.body.velocity.map(|v| v * 0.5);
        } else {
            let drag = [0.5_f32, 0.8, 0.5].map(f64::from);
            self.body.velocity = times(self.body.velocity, drag);
            self.settle(falling, gravity);
        }
        self.body.velocity[1] -= gravity / 4.0;
        self.hop_out(from);
    }

    /// The speed of the next tick of a glide.
    fn lift(&self, mut v: [f64; 3]) -> [f64; 3] {
        let [lx, _, lz] = look(self.body.yaw, self.body.pitch);
        let lean = self.body.pitch * DEGREE;
        let ahead = (lx * lx + lz * lz).sqrt();
        let speed = (v[0] * v[0] + v[2] * v[2]).sqrt();
        let level = f64::from(lean).cos();
        let lift = level * level;
        v[1] += self.gravity(v[1]) * (-1.0 + lift * 0.75);
        if v[1] < 0.0 && ahead > 0.0 {
            let turned = v[1] * -0.1 * lift;
            v = add(v, [lx * turned / ahead, turned, lz * turned / ahead]);
        }
        if lean < 0.0 && ahead > 0.0 {
            let turned = speed * f64::from(-sin(lean)) * 0.04;
            v = add(
                v,
                [-lx * turned / ahead, turned * 3.2, -lz * turned / ahead],
            );
        }
        if ahead > 0.0 {
            v[0] += (lx / ahead * speed - v[0]) * 0.1;
            v[2] += (lz / ahead * speed - v[2]) * 0.1;
        }
        times(v, [0.99_f32, 0.98, 0.99].map(f64::from))
    }

    fn glide(&mut self, input: [f32; 2]) {
        if self.climbing() {
            self.air(input);
            self.body.gliding = false;
            return;
        }
        self.body.velocity = self.lift(self.body.velocity);
        self.shift(self.body.velocity);
    }

    /// Swimming follows the look, up and down.
    fn dive(&mut self) {
        let [_, way, _] = look(self.body.yaw, self.body.pitch);
        let [x, y, z] = self.body.pos;
        let above = [floor(x), floor(y + 1.0 - 0.1), floor(z)];
        let state = self.blocks.block(above[0], above[1], above[2]);
        let covered = self.physics.traits_of(state).fluid.is_some();
        if way <= 0.0 || self.body.keys.jump || covered {
            let pull = if way < -0.2 { 0.085 } else { 0.06 };
            self.body.velocity[1] += (way - self.body.velocity[1]) * pull;
        }
    }

    /// `Squid.travel`: it only moves; out of water gravity pulls it straight down.
    fn drift(&mut self) {
        if !self.wet.in_water() {
            let y = self.body.velocity[1];
            self.body.velocity = [0.0, (y - self.gravity(y)) * f64::from(0.98_f32), 0.0];
        }
        self.shift(self.body.velocity);
    }

    pub(super) fn travel(&mut self, input: [f32; 2]) {
        if self.body.drifts {
            return self.drift();
        }
        self.hover();
        if self.body.swimming && !self.body.flying {
            self.dive();
        }
        let rise = self.body.velocity[1];
        if self.wet.in_liquid() && !self.body.flying {
            if self.wet.in_water() && self.body.swims {
                self.swim(input);
            } else if self.wet.in_water() {
                self.water(input);
            } else {
                self.lava(input);
            }
        } else if self.body.gliding {
            self.glide(input);
        } else {
            self.air(input);
        }
        if self.body.flying {
            self.body.velocity[1] = rise * 0.6;
        }
    }
}
