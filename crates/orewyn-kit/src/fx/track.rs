//! Values that change over time: easing curves and keyframes.

use alloc::vec::Vec;
use core::f64::consts::PI;

use crate::geom::Vec3;

/// How a change speeds up and slows down.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Easing {
    /// The same speed throughout.
    #[default]
    Linear,
    /// Starts slowly.
    In,
    /// Ends slowly.
    Out,
    /// Starts and ends slowly.
    InOut,
    /// Goes a little past the end and settles back.
    Overshoot,
    /// Bounces at the end.
    Bounce,
    /// Jumps at the end.
    Step,
}

impl Easing {
    /// The eased progress for `t` from 0 to 1.
    #[must_use]
    pub fn apply(self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Self::Linear => t,
            Self::In => t * t * t,
            Self::Out => 1.0 - libm::pow(1.0 - t, 3.0),
            Self::InOut => 0.5 - libm::cos(PI * t) / 2.0,
            Self::Overshoot => {
                let u = t - 1.0;
                1.0 + u * u * (2.70158 * u + 1.70158)
            }
            Self::Bounce => bounce(t),
            Self::Step => libm::floor(t),
        }
    }
}

fn bounce(t: f64) -> f64 {
    let (shift, base) = match t {
        t if t < 1.0 / 2.75 => (0.0, 0.0),
        t if t < 2.0 / 2.75 => (1.5 / 2.75, 0.75),
        t if t < 2.5 / 2.75 => (2.25 / 2.75, 0.9375),
        _ => (2.625 / 2.75, 0.984_375),
    };
    7.5625 * (t - shift) * (t - shift) + base
}

/// A value that a [`Track`] can move between.
pub trait Lerp: Copy {
    /// The value part of the way to `to`.
    #[must_use]
    fn between(self, to: Self, t: f64) -> Self;
}

impl Lerp for f64 {
    fn between(self, to: Self, t: f64) -> Self {
        self + (to - self) * t
    }
}

impl Lerp for Vec3 {
    fn between(self, to: Self, t: f64) -> Self {
        self.lerp(to, t)
    }
}

/// Keyframes: a value at given ticks. Before the first it holds the first
/// value, after the last the last one.
#[derive(Debug, Clone, PartialEq)]
pub struct Track<T: Lerp> {
    first: T,
    keys: Vec<(u32, T, Easing)>,
}

impl<T: Lerp> Track<T> {
    /// A track that starts at `value`, at tick 0.
    #[must_use]
    pub const fn new(value: T) -> Self {
        Self {
            first: value,
            keys: Vec::new(),
        }
    }

    /// Reaches `value` at `tick`, moving from the key before with `easing`.
    /// A tick earlier than the last key is moved up to it.
    #[must_use]
    pub fn to(mut self, tick: u32, value: T, easing: Easing) -> Self {
        let tick = tick.max(self.keys.last().map_or(0, |k| k.0));
        self.keys.push((tick, value, easing));
        self
    }

    /// The value at `tick`.
    #[must_use]
    pub fn at(&self, tick: u32) -> T {
        let (mut from_tick, mut from) = (0, self.first);
        for &(end, value, easing) in &self.keys {
            if tick < end {
                let t = f64::from(tick - from_tick) / f64::from(end - from_tick);
                return from.between(value, easing.apply(t));
            }
            (from_tick, from) = (end, value);
        }
        from
    }
}
