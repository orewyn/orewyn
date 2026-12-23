//! Particles made from `loam::kit` patterns: smoke, a turning gear of sparks, a ring on the
//! plaza and a glow around the airship.

use alloc::vec::Vec;

use loam::kit::geom::Vec3;
use loam::kit::patterns;
use loam::prelude::*;

use crate::layout::{BALLOON, BOILER, CHIMNEYS, DECK, GEAR};

/// One effect is drawn every this many ticks, each in turn, so a player gets a few dozen
/// particle calls at a time.
/// ponytail: every player gets every effect; send only the near ones when a lobby is crowded.
const EVERY: u64 = 4;

fn points(effect: u64, turn: u64) -> (&'static str, Vec<Vec3>) {
    #[allow(clippy::cast_precision_loss, reason = "a small angle")]
    let yaw = (turn % 360) as f64 * 6.0;
    match effect {
        0 => {
            let mut smoke = Vec::new();
            for (base, height) in CHIMNEYS {
                let top = base.offset(0, i32::try_from(height).unwrap_or(0) + 1, 0);
                if let Ok(mut helix) = patterns::helix(top.center(), 0.7, 3.0, 1.5, 8) {
                    patterns::rotate(&mut helix, top.center(), yaw);
                    smoke.append(&mut helix);
                }
            }
            ("cloud", smoke)
        }
        1 => {
            // The gear faces south: the flat polygon is stood upright.
            let flat = patterns::polygon(Vec3::new(0.0, 0.0, 0.0), 7.0, 8, 3);
            let mut flat = flat.unwrap_or_default();
            patterns::rotate(&mut flat, Vec3::new(0.0, 0.0, 0.0), yaw / 4.0);
            let hub = GEAR.center();
            let upright = flat.iter().map(|p| hub + Vec3::new(p.x, p.z, 1.0));
            ("wax_off", upright.collect())
        }
        2 => {
            let ring = Vec3::new(0.5, f64::from(DECK) + 1.2, 0.5);
            let mut points = patterns::circle(ring, 4.5, 24).unwrap_or_default();
            patterns::rotate(&mut points, ring, yaw);
            ("end_rod", points)
        }
        _ => {
            let top = BOILER.offset(0, 4, 0).center();
            let mut points = patterns::sphere(BALLOON.center(), 9.0, 24).unwrap_or_default();
            points.extend(patterns::circle(top, 1.0, 6).unwrap_or_default());
            ("electric_spark", points)
        }
    }
}

fn show<'a>(
    ctx: &mut Ctx,
    players: impl Iterator<Item = &'a PlayerHandle>,
    particle: &str,
    points: &[Vec3],
) {
    for player in players {
        for p in points {
            let _ = ctx.particle(*player, particle, [p.x, p.y, p.z], [0.0; 3], 1);
        }
    }
}

pub fn tick<'a>(ctx: &mut Ctx, players: impl Iterator<Item = &'a PlayerHandle>) {
    let tick = ctx.tick();
    if !tick.is_multiple_of(EVERY) {
        return;
    }
    let (particle, points) = points(tick / EVERY % 4, tick / EVERY / 4);
    show(ctx, players, particle, &points);
}

/// The steam burst of a swing: a ball of cloud around the player, seen by all.
pub fn burst<'a>(ctx: &mut Ctx, players: impl Iterator<Item = &'a PlayerHandle>, feet: Vec3) {
    let heart = feet + Vec3::new(0.0, 1.0, 0.0);
    let ball = patterns::sphere(heart, 1.5, 32).unwrap_or_default();
    show(ctx, players, "cloud", &ball);
}
