//! A layer: some points, a particle, and how they move and change.

use alloc::vec::Vec;

use super::{Easing, Gradient, Particle, Track};
use crate::geom::Vec3;

/// What a gradient follows along a layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ColorBy {
    /// The order of the points.
    Index,
    /// Low to high.
    Height,
    /// Near to far from the layer's vertical axis.
    Radius,
    /// The layer's age.
    Time,
}

/// The velocity the client gives each particle, which it then moves by itself.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[non_exhaustive]
pub enum Motion {
    /// The particle's own motion.
    #[default]
    Still,
    /// Away from the layer's origin, this fast.
    Outward(f64),
    /// Towards the layer's origin.
    Inward(f64),
    /// Around the vertical axis.
    Swirl(f64),
    /// The same velocity for every particle.
    Fixed(Vec3),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Wave {
    pub direction: Vec3,
    pub amplitude: f64,
    pub wavelength: f64,
    pub period: u32,
}

/// Points and a particle, with modifiers. Every method returns the layer, so
/// an effect reads as one expression. Times are in ticks from the start of
/// the layer.
#[derive(Debug, Clone, PartialEq)]
pub struct Layer {
    pub(super) points: Vec<Vec3>,
    pub(super) particle: Particle,
    pub(super) start: u32,
    pub(super) duration: u32,
    pub(super) every: u32,
    pub(super) sparse: u32,
    pub(super) offset: Track<Vec3>,
    pub(super) scale: Track<f64>,
    pub(super) spin: Vec<(Vec3, f64)>,
    pub(super) reveal: Option<(u32, Easing)>,
    pub(super) tail: Option<usize>,
    pub(super) morph: Option<(Vec<Vec3>, u32, Easing)>,
    pub(super) wave: Option<Wave>,
    pub(super) jitter: Option<(f64, u64)>,
    pub(super) fly: Option<(f64, f64)>,
    pub(super) motion: Motion,
    pub(super) colors: Option<(Gradient, ColorBy, f64)>,
}

impl Layer {
    /// A layer that draws `points` (relative to the effect's anchor) every
    /// tick for one second.
    #[must_use]
    pub fn new(points: Vec<Vec3>, particle: Particle) -> Self {
        Self {
            points,
            particle,
            start: 0,
            duration: 20,
            every: 1,
            sparse: 1,
            offset: Track::new(Vec3::default()),
            scale: Track::new(1.0),
            spin: Vec::new(),
            reveal: None,
            tail: None,
            morph: None,
            wave: None,
            jitter: None,
            fly: None,
            motion: Motion::Still,
            colors: None,
        }
    }

    /// Starts `ticks` after the effect.
    #[must_use]
    pub fn delay(mut self, ticks: u32) -> Self {
        self.start = ticks;
        self
    }

    /// Lasts `ticks`.
    #[must_use]
    pub fn lasts(mut self, ticks: u32) -> Self {
        self.duration = ticks;
        self
    }

    /// Draws only every `ticks`th tick: particles live a while on the client.
    #[must_use]
    pub fn every(mut self, ticks: u32) -> Self {
        self.every = ticks.max(1);
        self
    }

    /// Draws one point in `n` each time, a different one each time: the same
    /// look for a fraction of the packets.
    #[must_use]
    pub fn sparse(mut self, n: u32) -> Self {
        self.sparse = n.max(1);
        self
    }

    /// Moves the layer along keyframes.
    #[must_use]
    pub fn path(mut self, offset: Track<Vec3>) -> Self {
        self.offset = offset;
        self
    }

    /// Places the layer at a fixed offset from the anchor.
    #[must_use]
    pub fn shifted(self, offset: Vec3) -> Self {
        self.path(Track::new(offset))
    }

    /// Grows and shrinks the layer along keyframes.
    #[must_use]
    pub fn scale(mut self, scale: Track<f64>) -> Self {
        self.scale = scale;
        self
    }

    /// Turns the layer about `axis`; calls add up, in order.
    #[must_use]
    pub fn spin(mut self, axis: Vec3, degrees_per_tick: f64) -> Self {
        self.spin.push((axis, degrees_per_tick));
        self
    }

    /// Draws the points in order over `ticks`, as a pen would.
    #[must_use]
    pub fn reveal(mut self, ticks: u32, easing: Easing) -> Self {
        self.reveal = Some((ticks.max(1), easing));
        self
    }

    /// Keeps only the newest `points` of a [reveal](Self::reveal): a comet.
    #[must_use]
    pub fn tail(mut self, points: usize) -> Self {
        self.tail = Some(points);
        self
    }

    /// Turns the shape into another over `ticks`. Point `i` goes to point `i`
    /// of `target`, wrapping when the counts differ.
    #[must_use]
    pub fn morph(mut self, target: Vec<Vec3>, ticks: u32, easing: Easing) -> Self {
        self.morph = Some((target, ticks.max(1), easing));
        self
    }

    /// A wave runs along the points: each swings in `direction` by up to
    /// `amplitude`, one swing every `wavelength` points and `period` ticks.
    #[must_use]
    pub fn wave(mut self, direction: Vec3, amplitude: f64, wavelength: f64, period: u32) -> Self {
        self.wave = Some(Wave {
            direction,
            amplitude,
            wavelength: wavelength.max(1.0),
            period: period.max(1),
        });
        self
    }

    /// Shakes each point by up to `amount` blocks, differently each tick.
    #[must_use]
    pub fn jitter(mut self, amount: f64, seed: u64) -> Self {
        self.jitter = Some((amount, seed));
        self
    }

    /// Throws the points away from the origin like sparks: each is at
    /// `point * speed * age`, and falls by `gravity` blocks per tick².
    #[must_use]
    pub fn fly(mut self, speed: f64, gravity: f64) -> Self {
        self.fly = Some((speed, gravity));
        self
    }

    /// The velocity the client gives the particles.
    #[must_use]
    pub fn motion(mut self, motion: Motion) -> Self {
        self.motion = motion;
        self
    }

    /// Colours the particles from a gradient, which moves along by `scroll`
    /// of its length each tick.
    #[must_use]
    pub fn colors(mut self, gradient: Gradient, by: ColorBy, scroll: f64) -> Self {
        self.colors = Some((gradient, by, scroll));
        self
    }

    /// The tick after the layer's last, counted from the effect's start.
    #[must_use]
    pub const fn end(&self) -> u32 {
        self.start.saturating_add(self.duration)
    }
}
