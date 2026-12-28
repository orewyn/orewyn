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

/// The bytes of one call. Offsets are from `origin`, a point of the effect, so
/// `f32` is exact enough wherever it is.
fn encode(styles: &[Particle], dots: &[Dot], origin: Vec3) -> Vec<u8> {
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

/// The bytes of a burst: one kind, no dots, and the centre as the origin.
#[cfg_attr(
    not(orewyn_worlds),
    allow(dead_code, reason = "only the host calls need it")
)]
fn kind(particle: &Particle, centre: Vec3) -> Vec<u8> {
    encode(core::slice::from_ref(particle), &[], centre)
}

/// The calls that show a frame.
#[cfg_attr(
    not(orewyn_worlds),
    allow(dead_code, reason = "only the host calls need it")
)]
fn calls(frame: &Frame) -> impl Iterator<Item = Vec<u8>> {
    frame.dots().chunks(CALL).map(|dots| {
        let origin = dots.first().map(|d| d.at).unwrap_or_default();
        encode(frame.styles(), dots, origin)
    })
}

#[cfg(orewyn_worlds)]
mod host {
    use super::{Frame, Particle, Vec3, calls, kind};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::world::host::display::write;

    impl Ctx {
        /// Shows `count` particles to this player, at most 1000. The particle is a vanilla
        /// one that takes no options, such as `flame` or `heart`. The particles spread
        /// around `at` by `spread` blocks on each axis.
        ///
        /// # Errors
        ///
        /// When the handle is stale, a value is not finite or `count` is too high.
        pub fn particle(
            &mut self,
            player: PlayerHandle,
            particle: &str,
            at: impl Into<Vec3>,
            spread: impl Into<Vec3>,
            count: u32,
        ) -> Result<(), Error> {
            let Vec3 { x, y, z } = at.into();
            let [dx, dy, dz] = <[f64; 3]>::from(spread.into());
            Ok(write::particle(
                player.to_wit(),
                particle,
                x,
                y,
                z,
                dx,
                dy,
                dz,
                count,
            )?)
        }

        /// Shows this player one packet of a particle with its options, as vanilla's
        /// `/particle` does. The `count` particles, at most 16384, spread around `at`
        /// by `spread` blocks on each axis, and each flies off with at most `speed`.
        /// A `count` of 0 shows one particle that flies the way of `spread`, `speed`
        /// times as fast. [`Particle::forced`] is the `force` of the command.
        ///
        /// # Errors
        ///
        /// When the handle is stale, a value is not finite, `speed` is negative,
        /// `count` is too high or a block state does not exist.
        pub fn particle_burst(
            &mut self,
            player: PlayerHandle,
            particle: &Particle,
            at: impl Into<Vec3>,
            spread: impl Into<Vec3>,
            speed: f32,
            count: u32,
        ) -> Result<(), Error> {
            #[allow(clippy::cast_possible_truncation, reason = "an f32 on the wire")]
            let [dx, dy, dz] = <[f64; 3]>::from(spread.into()).map(|v| v as f32);
            let kind = kind(particle, at.into());
            Ok(write::particle_burst(
                player.to_wit(),
                &kind,
                dx,
                dy,
                dz,
                speed,
                count,
            )?)
        }

        /// Shows a [`Frame`] of particles to this
        /// player: colours, options and velocities, in as few calls as fit.
        ///
        /// # Errors
        ///
        /// When the handle is stale, or a block state does not exist.
        pub fn show(&mut self, player: PlayerHandle, frame: &Frame) -> Result<(), Error> {
            for batch in calls(frame) {
                write::particles(player.to_wit(), &batch)?;
            }
            Ok(())
        }
    }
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
