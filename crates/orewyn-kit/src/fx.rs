//! Animated particle effects.
//!
//! An [`Effect`] is layers on one timeline. A [`Layer`] is points (from
//! [`crate::patterns`] or your own), a [`Particle`] and modifiers: spin,
//! paths, growth, drawing on, morphing, waves, jitter, sparks, gradients.
//! Ask an effect for the [`Frame`] of a tick and show it (`ctx.show`), or let
//! a [`Stage`] run effects for you. [`presets`] has ready-made ones.
//!
//! An effect is a plain value and computing a frame calls nothing: the same
//! tick gives the same frame on every instance and in every replay.
//!
//! ```
//! use orewyn_kit::fx::{Anchor, Color, Easing, Effect, Layer, Particle, Track};
//! use orewyn_kit::geom::Vec3;
//! use orewyn_kit::patterns;
//!
//! let ring = patterns::circle(Vec3::default(), 1.0, 32)?;
//! let pulse = Track::new(0.5).to(20, 3.0, Easing::Out);
//! let effect = Effect::new().layer(
//!     Layer::new(ring, Particle::dust(Color::hex(0x33_ccff), 1.0))
//!         .lasts(40)
//!         .spin(Vec3::new(0.0, 1.0, 0.0), 6.0)
//!         .scale(pulse),
//! );
//! let frame = effect.frame(10, &Anchor::at(Vec3::new(0.5, 65.0, 0.5)));
//! assert_eq!(frame.dots().len(), 32);
//! # Ok::<(), patterns::TooMany>(())
//! ```

mod color;
mod effect;
mod frame;
mod layer;
mod particle;
pub mod presets;
mod sample;
mod stage;
mod track;

pub use color::{Color, Gradient};
pub use effect::{Anchor, Effect};
pub use frame::{Dot, Frame, MAX_DOTS, MAX_STYLES};
pub use layer::{ColorBy, Layer, Motion};
pub use particle::{Data, Particle};
pub use stage::{EffectId, MAX_PLAYING, Stage};
pub use track::{Easing, Lerp, Track};

#[cfg(test)]
mod tests;
