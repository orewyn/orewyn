//! An effect: layers on one timeline, drawn at an anchor.

use alloc::vec::Vec;

use super::{Data, Frame, Layer, Particle};
use crate::geom::Vec3;

/// Where an effect is drawn, and which way it faces.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Anchor {
    /// The effect's origin in the world.
    pub at: Vec3,
    /// `[yaw, pitch]` in degrees, or `None` to draw in world axes.
    pub facing: Option<[f64; 2]>,
}

impl Anchor {
    /// At a point, in world axes: `+x` is east, `+z` south.
    #[must_use]
    pub const fn at(at: Vec3) -> Self {
        Self { at, facing: None }
    }

    /// At a point, turned as a player looks: the effect's `+z` points
    /// forward, `+x` to the right and `+y` up. Pass the player's yaw and
    /// pitch.
    #[must_use]
    pub const fn facing(at: Vec3, yaw: f64, pitch: f64) -> Self {
        Self {
            at,
            facing: Some([yaw, pitch]),
        }
    }

    /// A direction of the effect in world axes.
    #[must_use]
    pub fn direction(&self, v: Vec3) -> Vec3 {
        let Some([yaw, pitch]) = self.facing else {
            return v;
        };
        // Right is -x for a player who looks south; positive pitch looks down.
        Vec3::new(-v.x, v.y, v.z)
            .rotate_about(Vec3::new(1.0, 0.0, 0.0), pitch)
            .rotate_yaw(yaw)
    }

    /// A point of the effect in the world.
    #[must_use]
    pub fn point(&self, p: Vec3) -> Vec3 {
        self.at + self.direction(p)
    }

    /// Moves a particle's target with the anchor.
    pub(super) fn particle(&self, mut p: Particle) -> Particle {
        if let Data::Trail { target, .. } = &mut p.data {
            *target = self.point(*target);
        }
        p
    }
}

/// Layers on one timeline. It is a value: the same tick always draws the same
/// frame, so it can be tested, replayed and shared between players.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Effect {
    layers: Vec<Layer>,
    period: Option<u32>,
}

impl Effect {
    /// An effect with no layers.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            layers: Vec::new(),
            period: None,
        }
    }

    /// Adds a layer.
    #[must_use]
    pub fn layer(mut self, layer: Layer) -> Self {
        self.layers.push(layer);
        self
    }

    /// Adds the layers of `other`, starting `ticks` later.
    #[must_use]
    pub fn then(mut self, ticks: u32, other: Self) -> Self {
        self.layers.extend(other.layers.into_iter().map(|mut l| {
            l.start = l.start.saturating_add(ticks);
            l
        }));
        self
    }

    /// Starts over every `period` ticks and never ends.
    #[must_use]
    pub fn looping(mut self, period: u32) -> Self {
        self.period = Some(period.max(1));
        self
    }

    /// The ticks the effect lasts, or `None` when it loops.
    #[must_use]
    pub fn length(&self) -> Option<u32> {
        let end = self.layers.iter().map(Layer::end).max().unwrap_or(0);
        self.period.is_none().then_some(end)
    }

    /// Adds the particles of tick `age` to `frame`.
    pub fn draw(&self, age: u32, anchor: &Anchor, frame: &mut Frame) {
        let tick = self.period.map_or(age, |p| age % p);
        for layer in &self.layers {
            layer.draw(tick, anchor, frame);
        }
    }

    /// The particles of tick `age`.
    #[must_use]
    pub fn frame(&self, age: u32, anchor: &Anchor) -> Frame {
        let mut frame = Frame::new();
        self.draw(age, anchor, &mut frame);
        frame
    }
}
