//! The wire form of a [`Frame`] for `host:display/write.particles`, and the
//! calls that show one.

use alloc::vec::Vec;

use crate::particles::{Data, Dot, Frame, Particle};
use crate::text::Rgb;
use crate::vec3::Vec3;

/// The most particles one host call takes.
const CALL: usize = 2048;

#[allow(clippy::cast_possible_truncation, reason = "an f32 on the wire")]
fn vector(out: &mut Vec<u8>, v: Vec3) {
    for n in [v.x, v.y, v.z] {
        out.extend_from_slice(&(n as f32).to_le_bytes());
    }
}

fn word(out: &mut Vec<u8>, v: u32) {
    out.extend_from_slice(&v.to_le_bytes());
}

fn real(out: &mut Vec<u8>, v: f32) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// `0xRRGGBB`.
fn rgb(Rgb(r, g, b): Rgb) -> u32 {
    u32::from_be_bytes([0, r, g, b])
}

fn data(out: &mut Vec<u8>, data: Data, origin: Vec3) {
    let dust = |scale: f32| scale.clamp(0.01, 4.0);
    match data {
        Data::Dust { color, scale } => {
            out.push(1);
            word(out, rgb(color));
            real(out, dust(scale));
        }
        Data::Transition { from, to, scale } => {
            out.push(2);
            word(out, rgb(from));
            word(out, rgb(to));
            real(out, dust(scale));
        }
        Data::Tint { color, alpha } => {
            out.push(3);
            word(out, u32::from(alpha) << 24 | rgb(color));
        }
        Data::Spell { color, power } => {
            out.push(4);
            word(out, 0xff00_0000 | rgb(color));
            real(out, power);
        }
        Data::Block(state) => {
            out.push(5);
            word(out, state);
        }
        Data::Amount(amount) => {
            out.push(6);
            real(out, amount);
        }
        Data::Delay(ticks) => {
            out.push(7);
            word(out, ticks);
        }
        Data::Trail {
            target,
            color,
            ticks,
        } => {
            out.push(8);
            vector(out, target - origin);
            word(out, rgb(color));
            word(out, ticks);
        }
        Data::None => out.push(0),
    }
}

/// The bytes of one call. Offsets are from the first dot, so `f32` is exact
/// enough wherever the effect is.
fn encode(styles: &[Particle], dots: &[Dot]) -> Vec<u8> {
    let origin = dots.first().map(|d| d.at).unwrap_or_default();
    let mut out = Vec::with_capacity(64 + dots.len() * 25);
    for n in [origin.x, origin.y, origin.z] {
        out.extend_from_slice(&n.to_le_bytes());
    }
    // A frame holds at most 64 styles.
    out.push(u8::try_from(styles.len()).unwrap_or(0));
    for style in styles {
        let name = style.name.as_bytes();
        let name = &name[..name.len().min(64)];
        out.push(u8::try_from(name.len()).unwrap_or(0));
        out.extend_from_slice(name);
        out.push(u8::from(style.force));
        data(&mut out, style.data, origin);
    }
    for dot in dots {
        out.push(dot.style);
        vector(&mut out, dot.at - origin);
        vector(&mut out, dot.motion);
    }
    out
}

/// The calls that show a frame.
#[cfg_attr(
    not(orewyn_worlds),
    allow(dead_code, reason = "only the host calls need it")
)]
pub(super) fn calls(frame: &Frame) -> impl Iterator<Item = Vec<u8>> {
    frame
        .dots()
        .chunks(CALL)
        .map(|dots| encode(frame.styles(), dots))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_frame_over_one_call_is_split_and_an_empty_one_makes_none() {
        let mut frame = Frame::new();
        assert_eq!(calls(&frame).count(), 0);
        let dust = Particle::dust(Rgb(255, 255, 255), 1.0);
        for _ in 0..=CALL {
            frame.push(&dust, Vec3::default(), Vec3::default());
        }
        let sizes: Vec<usize> = calls(&frame).map(|c| c.len()).collect();
        // Origin, count, one dust style (name, force, tag, colour, size), dots.
        let head = 24 + 1 + (1 + 4 + 1 + 1 + 8);
        assert_eq!(sizes, [head + CALL * 25, head + 25]);
    }
}
