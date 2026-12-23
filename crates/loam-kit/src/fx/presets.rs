//! Ready-made effects. Each is an ordinary [`Effect`] made of public parts:
//! read one as an example, or add layers to it.

use alloc::vec::Vec;

use super::{ColorBy, Easing, Effect, Gradient, Layer, Motion, Particle, Track};
use crate::geom::Vec3;
use crate::patterns::{self, TooMany};

const UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);
const ORIGIN: Vec3 = Vec3::new(0.0, 0.0, 0.0);

/// A rune circle on the ground: two rings and a star that draw themselves and
/// turn against each other. Loops.
///
/// # Errors
/// [`TooMany`] for a radius that needs too many points.
pub fn magic_circle(radius: f64, colors: &Gradient) -> Result<Effect, TooMany> {
    let dust = Particle::dust(colors.at(0.0), 0.7);
    let outer = patterns::circle(ORIGIN, radius, 48)?;
    let inner = patterns::circle(ORIGIN, radius * 0.82, 32)?;
    let star = patterns::star(ORIGIN, radius * 0.82, radius * 0.34, 5, 6)?;
    let layer = |points, spin| {
        Layer::new(points, dust.clone())
            .lasts(200)
            .every(2)
            .reveal(30, Easing::InOut)
            .spin(UP, spin)
            .colors(colors.clone(), ColorBy::Index, 0.02)
    };
    Ok(Effect::new()
        .layer(layer(outer, 2.0))
        .layer(layer(inner, -2.0))
        .layer(layer(star, 1.0).delay(20))
        .looping(200))
}

/// A tornado of `height` blocks: rings that widen upwards and spin. Loops.
///
/// # Errors
/// [`TooMany`] for a height that needs too many points.
pub fn tornado(height: f64) -> Result<Effect, TooMany> {
    let funnel = patterns::sample(160, |t| {
        let a = t * 9.0 * core::f64::consts::TAU;
        let r = 0.3 + t * height * 0.35;
        Vec3::new(r * libm::cos(a), t * height, r * libm::sin(a))
    })?;
    let cloud = Layer::new(funnel, Particle::new("cloud"))
        .lasts(20)
        .sparse(2)
        .spin(UP, 18.0)
        .jitter(0.12, 1)
        .motion(Motion::Swirl(0.08));
    Ok(Effect::new().layer(cloud).looping(20))
}

/// An upright oval gate that faces the anchor's `z` axis, with a swirl that
/// pulls inwards. Loops.
///
/// # Errors
/// [`TooMany`] for a radius that needs too many points.
pub fn portal(radius: f64, colors: &Gradient) -> Result<Effect, TooMany> {
    let oval = |p: Vec<Vec3>| -> Vec<Vec3> {
        p.into_iter()
            .map(|p| Vec3::new(p.x * 0.7, p.z, 0.0))
            .collect()
    };
    let rim = oval(patterns::circle(ORIGIN, radius, 56)?);
    let arms = oval(patterns::spiral(ORIGIN, 0.1, radius * 0.95, 3.0, 90)?);
    let dust = Particle::dust(colors.at(0.0), 1.0);
    let center = Vec3::new(0.0, radius, 0.0);
    Ok(Effect::new()
        .layer(
            Layer::new(rim, dust.clone())
                .shifted(center)
                .lasts(60)
                .every(3)
                .colors(colors.clone(), ColorBy::Index, 0.015),
        )
        .layer(
            Layer::new(
                arms,
                Particle {
                    data: dust.data,
                    ..dust
                },
            )
            .shifted(center)
            .lasts(60)
            .sparse(3)
            .spin(Vec3::new(0.0, 0.0, 1.0), -12.0)
            .colors(colors.clone(), ColorBy::Radius, -0.03),
        )
        .looping(60))
}

/// A rocket that climbs `height` blocks and bursts into falling sparks.
///
/// # Errors
/// [`TooMany`] never; the counts are fixed.
pub fn firework(height: f64, colors: &Gradient) -> Result<Effect, TooMany> {
    let top = Vec3::new(0.0, height, 0.0);
    let trail = patterns::line(ORIGIN, top, 0.5)?;
    let sparks = patterns::sphere(ORIGIN, 1.0, 120)?;
    Ok(Effect::new()
        .layer(
            Layer::new(trail, Particle::new("firework"))
                .lasts(20)
                .reveal(20, Easing::Out)
                .tail(3),
        )
        .layer(
            Layer::new(sparks, Particle::dust(colors.at(0.0), 1.2).forced())
                .delay(20)
                .lasts(24)
                .every(2)
                .shifted(top)
                .fly(0.35, 0.012)
                .colors(colors.clone(), ColorBy::Height, 0.0),
        ))
}

/// A ring that rushes out to `radius` blocks in `ticks` and slows.
///
/// # Errors
/// [`TooMany`] never; the counts are fixed.
pub fn shockwave(radius: f64, ticks: u32, particle: Particle) -> Result<Effect, TooMany> {
    let ring = patterns::circle(ORIGIN, 1.0, 72)?;
    let grow = Track::new(0.2).to(ticks, radius, Easing::Out);
    Ok(Effect::new().layer(Layer::new(ring, particle).lasts(ticks).scale(grow)))
}

/// A beam from the anchor to `to` (in the effect's space) with two strands
/// that wind around it, for `ticks`.
///
/// # Errors
/// [`TooMany`] when the beam is too long.
pub fn beam(to: Vec3, ticks: u32, colors: &Gradient) -> Result<Effect, TooMany> {
    let core = patterns::line(ORIGIN, to, 0.3)?;
    // Two directions at right angles to the beam.
    let flat = Vec3::new(-to.z, 0.0, to.x).normalized();
    let side = if flat == ORIGIN {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        flat
    };
    let over = side.rotate_about(to, 90.0);
    let turns = to.length() / 4.0;
    let strand = |sign: f64| -> Result<Layer, TooMany> {
        let points = patterns::sample(core.len(), |t| {
            let a = t * turns * core::f64::consts::TAU;
            to * t + (side * libm::cos(a) + over * libm::sin(a)) * (0.4 * sign)
        })?;
        Ok(Layer::new(points, Particle::dust(colors.at(0.0), 0.6))
            .lasts(ticks)
            .spin(to, 15.0)
            .colors(colors.clone(), ColorBy::Index, 0.03))
    };
    Ok(Effect::new()
        .layer(
            Layer::new(core.clone(), Particle::new("end_rod"))
                .lasts(ticks)
                .sparse(2),
        )
        .layer(strand(1.0)?)
        .layer(strand(-1.0)?))
}
