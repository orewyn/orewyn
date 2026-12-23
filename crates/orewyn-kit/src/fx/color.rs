//! Colours and gradients for particles that take a colour.

use alloc::vec::Vec;

/// A colour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Color {
    /// Red.
    pub r: u8,
    /// Green.
    pub g: u8,
    /// Blue.
    pub b: u8,
}

fn byte(v: f64) -> u8 {
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "clamped to 0..=255"
    )]
    {
        libm::round(v.clamp(0.0, 255.0)) as u8
    }
}

impl Color {
    /// White.
    pub const WHITE: Self = Self::new(255, 255, 255);

    /// A colour.
    #[must_use]
    pub const fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    /// A colour from `0xRRGGBB`.
    #[must_use]
    pub const fn hex(rgb: u32) -> Self {
        let [_, r, g, b] = rgb.to_be_bytes();
        Self::new(r, g, b)
    }

    /// `0xRRGGBB`.
    #[must_use]
    pub const fn rgb(self) -> u32 {
        u32::from_be_bytes([0, self.r, self.g, self.b])
    }

    /// A colour from a hue in degrees, and saturation and value from 0 to 1.
    #[must_use]
    pub fn hsv(hue: f64, saturation: f64, value: f64) -> Self {
        let h = libm::fmod(libm::fmod(hue, 360.0) + 360.0, 360.0) / 60.0;
        let (s, v) = (saturation.clamp(0.0, 1.0), value.clamp(0.0, 1.0));
        let channel = |n: f64| {
            let k = libm::fmod(n + h, 6.0);
            byte((v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)) * 255.0)
        };
        Self::new(channel(5.0), channel(3.0), channel(1.0))
    }

    /// The colour part of the way to `to`.
    #[must_use]
    pub fn mix(self, to: Self, t: f64) -> Self {
        let t = t.clamp(0.0, 1.0);
        let at = |a: u8, b: u8| byte(f64::from(a) + (f64::from(b) - f64::from(a)) * t);
        Self::new(at(self.r, to.r), at(self.g, to.g), at(self.b, to.b))
    }
}

/// Colour stops, spread evenly from 0 to 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Gradient(Vec<Color>);

impl Gradient {
    /// The steps a layer quantises a gradient to, so a frame holds few styles.
    pub const STEPS: u32 = 24;

    /// A gradient through `stops`.
    #[must_use]
    pub fn new(stops: &[Color]) -> Self {
        Self(stops.to_vec())
    }

    /// The whole hue circle.
    #[must_use]
    pub fn rainbow() -> Self {
        Self::new(
            &[
                0xff_0000, 0xff_ff00, 0x00_ff00, 0x00_ffff, 0x00_00ff, 0xff_00ff, 0xff_0000,
            ]
            .map(Color::hex),
        )
    }

    /// The colour at `t`, from 0 to 1; white when there are no stops.
    #[must_use]
    pub fn at(&self, t: f64) -> Color {
        let Some(last) = self.0.len().checked_sub(1) else {
            return Color::WHITE;
        };
        #[allow(clippy::cast_precision_loss, reason = "a few stops")]
        let x = t.clamp(0.0, 1.0) * last as f64;
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "from 0 to the last index"
        )]
        let i = (libm::floor(x) as usize).min(last);
        #[allow(clippy::cast_precision_loss, reason = "a few stops")]
        let part = x - i as f64;
        self.0[i].mix(self.0[(i + 1).min(last)], part)
    }
}
