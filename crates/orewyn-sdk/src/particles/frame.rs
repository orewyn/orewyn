//! One tick's particles: a small table of styles and the dots that use them.

use alloc::vec::Vec;

use super::Particle;
use crate::vec3::Vec3;

/// The most dots a frame holds. More dots are counted in [`Frame::dropped`].
pub const MAX_DOTS: usize = 8192;

/// The most different particles a frame holds.
pub const MAX_STYLES: usize = 64;

/// One particle to show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dot {
    /// Which entry of [`Frame::styles`].
    pub style: u8,
    /// Where.
    pub at: Vec3,
    /// The velocity the client gives it, in blocks per tick. Zero keeps the
    /// particle's own motion.
    pub motion: Vec3,
}

/// The particles of one tick, ready to show.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Frame {
    styles: Vec<Particle>,
    dots: Vec<Dot>,
    dropped: usize,
}

impl Frame {
    /// An empty frame.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            styles: Vec::new(),
            dots: Vec::new(),
            dropped: 0,
        }
    }

    /// Adds a particle. Past [`MAX_DOTS`] or [`MAX_STYLES`], or at a point
    /// that is not finite, it is dropped and counted.
    pub fn push(&mut self, particle: &Particle, at: Vec3, motion: Vec3) {
        let finite = [at.x, at.y, at.z, motion.x, motion.y, motion.z]
            .iter()
            .all(|v| v.is_finite());
        let style = finite.then(|| self.style(particle)).flatten();
        match style {
            Some(style) if self.dots.len() < MAX_DOTS => {
                self.dots.push(Dot { style, at, motion });
            }
            _ => self.dropped += 1,
        }
    }

    fn style(&mut self, particle: &Particle) -> Option<u8> {
        // Dots of one layer share a style, so look at the newest first.
        let found = self.styles.iter().rposition(|s| s == particle);
        let index = match found {
            Some(i) => i,
            None if self.styles.len() < MAX_STYLES => {
                self.styles.push(particle.clone());
                self.styles.len() - 1
            }
            None => return None,
        };
        u8::try_from(index).ok()
    }

    /// The particles that dots refer to.
    #[must_use]
    pub fn styles(&self) -> &[Particle] {
        &self.styles
    }

    /// The dots, in the order they were added.
    #[must_use]
    pub fn dots(&self) -> &[Dot] {
        &self.dots
    }

    /// How many particles did not fit.
    #[must_use]
    pub const fn dropped(&self) -> usize {
        self.dropped
    }

    /// Whether there is nothing to show.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.dots.is_empty()
    }
}
