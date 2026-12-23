//! Where a layer's particles are at one tick.

use core::f64::consts::TAU;

use super::{Anchor, ColorBy, Frame, Gradient, Layer, Motion, Particle};
use crate::geom::Vec3;
use crate::hash::unit;

/// The size of a layer's points, for colouring by height or radius.
struct Bounds {
    low: f64,
    high: f64,
    radius: f64,
}

impl Bounds {
    fn of(points: &[Vec3]) -> Self {
        let start = Self {
            low: f64::MAX,
            high: f64::MIN,
            radius: 0.0,
        };
        points.iter().fold(start, |b, p| Self {
            low: b.low.min(p.y),
            high: b.high.max(p.y),
            radius: b.radius.max(libm::hypot(p.x, p.z)),
        })
    }
}

impl Layer {
    /// Adds the layer's particles at `tick` of the effect to `frame`.
    pub(super) fn draw(&self, tick: u32, anchor: &Anchor, frame: &mut Frame) {
        let Some(age) = tick.checked_sub(self.start) else {
            return;
        };
        if age >= self.duration || !age.is_multiple_of(self.every) {
            return;
        }
        let (first, last) = self.revealed(age);
        let step = usize::try_from(self.sparse).unwrap_or(1).max(1);
        let turn = usize::try_from(age / self.every).unwrap_or(0) % step;
        let bounds = self.colors.as_ref().map(|_| Bounds::of(&self.points));
        for i in (first..last).filter(|i| i % step == turn) {
            let local = self.place(i, age);
            let velocity = self.velocity(local);
            let particle = match (&self.colors, &bounds) {
                (Some(c), Some(b)) => self.tinted(c, b, i, age),
                _ => self.particle.clone(),
            };
            frame.push(
                &anchor.particle(particle),
                anchor.point(local + self.offset.at(age)),
                anchor.direction(velocity),
            );
        }
    }

    /// The range of points that are drawn at this age.
    fn revealed(&self, age: u32) -> (usize, usize) {
        let count = self.points.len();
        let Some((ticks, easing)) = self.reveal else {
            return (0, count);
        };
        let done = easing.apply(f64::from(age.saturating_add(1)) / f64::from(ticks));
        #[allow(clippy::cast_precision_loss, reason = "at most MAX_POINTS")]
        let shown = libm::ceil(done * count as f64).max(0.0);
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "not negative, and clamped to the count next"
        )]
        let last = (shown as usize).min(count);
        let first = self.tail.map_or(0, |t| last.saturating_sub(t));
        (first, last)
    }

    /// Point `i` in the layer's own space at this age.
    fn place(&self, i: usize, age: u32) -> Vec3 {
        let mut p = self.points.get(i).copied().unwrap_or_default();
        if let Some((target, ticks, easing)) = &self.morph
            && let Some(to) = target.get(i % target.len().max(1))
        {
            p = p.lerp(*to, easing.apply(f64::from(age) / f64::from(*ticks)));
        }
        if let Some((speed, gravity)) = self.fly {
            let t = f64::from(age);
            p = p * (speed * t) - Vec3::new(0.0, gravity * t * t / 2.0, 0.0);
        }
        p = p * self.scale.at(age);
        for &(axis, degrees) in &self.spin {
            p = p.rotate_about(axis, degrees * f64::from(age));
        }
        #[allow(clippy::cast_precision_loss, reason = "at most MAX_POINTS")]
        let index = i as f64;
        if let Some(w) = &self.wave {
            let phase = index / w.wavelength - f64::from(age) / f64::from(w.period);
            p = p + w.direction * (w.amplitude * libm::sin(phase * TAU));
        }
        if let Some((amount, seed)) = self.jitter {
            let key = (u64::from(age) << 32) | i as u64;
            let off = |lane| unit(seed, key, lane) * 2.0 - 1.0;
            p = p + Vec3::new(off(0), off(1), off(2)) * amount;
        }
        p
    }

    fn velocity(&self, p: Vec3) -> Vec3 {
        match self.motion {
            Motion::Still => Vec3::default(),
            Motion::Outward(s) => p.normalized() * s,
            Motion::Inward(s) => p.normalized() * -s,
            Motion::Swirl(s) => Vec3::new(-p.z, 0.0, p.x).normalized() * s,
            Motion::Fixed(v) => v,
        }
    }

    fn tinted(
        &self,
        (gradient, by, scroll): &(Gradient, ColorBy, f64),
        b: &Bounds,
        i: usize,
        age: u32,
    ) -> Particle {
        let p = self.points.get(i).copied().unwrap_or_default();
        #[allow(clippy::cast_precision_loss, reason = "at most MAX_POINTS")]
        let along = match by {
            ColorBy::Index => i as f64 / self.points.len().max(1) as f64,
            ColorBy::Height => (p.y - b.low) / (b.high - b.low).max(f64::EPSILON),
            ColorBy::Radius => libm::hypot(p.x, p.z) / b.radius.max(f64::EPSILON),
            ColorBy::Time => f64::from(age) / f64::from(self.duration.max(1)),
        };
        let mut t = along + scroll * f64::from(age);
        if *scroll != 0.0 {
            t -= libm::floor(t);
        }
        let steps = f64::from(Gradient::STEPS);
        let t = libm::round(t * steps) / steps;
        self.particle.clone().colored(gradient.at(t))
    }
}
