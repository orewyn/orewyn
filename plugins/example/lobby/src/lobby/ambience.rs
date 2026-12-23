//! Particles made with `orewyn::kit::fx`: smoke, a turning gear of sparks, a rainbow ring on the
//! plaza and a glow around the airship.

use alloc::vec::Vec;

use orewyn::kit::fx::{Anchor, ColorBy, Effect, Frame, Gradient, Layer, Motion, Particle};
use orewyn::kit::geom::Vec3;
use orewyn::kit::patterns;
use orewyn::prelude::*;

use crate::layout::{BALLOON, BOILER, CHIMNEYS, DECK, GEAR};

/// One part is drawn every this many ticks, each in turn, so a player gets a few dozen
/// particles at a time.
/// ponytail: every player gets every effect; send only the near ones when a lobby is crowded.
const EVERY: u32 = 4;
/// The parts, one turn each.
const PARTS: u32 = 4;

const UP: Vec3 = Vec3::new(0.0, 1.0, 0.0);

/// A layer of the ambience that takes turn `turn`.
fn part(points: Vec<Vec3>, particle: &'static str, turn: u32) -> Layer {
    Layer::new(points, Particle::new(particle))
        .delay(turn * EVERY)
        .lasts(u32::MAX - turn * EVERY)
        .every(EVERY * PARTS)
}

fn smoke() -> Vec<Layer> {
    CHIMNEYS
        .iter()
        .filter_map(|&(base, height)| {
            let top = base.offset(0, i32::try_from(height).unwrap_or(0) + 1, 0);
            let helix = patterns::helix(Vec3::default(), 0.7, 3.0, 1.5, 8).ok()?;
            Some(
                part(helix, "cloud", 0)
                    .shifted(top.center())
                    .spin(UP, 0.4),
            )
        })
        .collect()
}

/// The whole ambience, in world positions.
fn effect() -> Effect {
    // The gear faces south: the flat polygon is stood upright.
    let flat = patterns::polygon(Vec3::default(), 7.0, 8, 3).unwrap_or_default();
    let gear = flat.iter().map(|p| Vec3::new(p.x, p.z, 1.0)).collect();
    let ring = patterns::circle(Vec3::default(), 4.5, 24).unwrap_or_default();
    let balloon = patterns::sphere(BALLOON.center(), 9.0, 24).unwrap_or_default();
    let boiler = patterns::circle(BOILER.offset(0, 4, 0).center(), 1.0, 6).unwrap_or_default();
    let mut effect = Effect::new()
        .layer(
            part(gear, "wax_off", 1)
                .spin(Vec3::new(0.0, 0.0, 1.0), 0.1)
                .shifted(GEAR.center()),
        )
        .layer(
            Layer::new(ring, Particle::dust(Gradient::rainbow().at(0.0), 1.0))
                .delay(2 * EVERY)
                .lasts(u32::MAX - 2 * EVERY)
                .every(EVERY * PARTS)
                .shifted(Vec3::new(0.5, f64::from(DECK) + 1.2, 0.5))
                .spin(UP, 0.4)
                .colors(Gradient::rainbow(), ColorBy::Index, 0.002),
        )
        .layer(part(balloon, "electric_spark", 3))
        .layer(part(boiler, "electric_spark", 3));
    for layer in smoke() {
        effect = effect.layer(layer);
    }
    effect
}

fn show<'a>(ctx: &mut Ctx, players: impl Iterator<Item = &'a PlayerHandle>, frame: &Frame) {
    if frame.is_empty() {
        return;
    }
    for player in players {
        let _ = ctx.show(*player, frame);
    }
}

pub fn tick<'a>(ctx: &mut Ctx, players: impl Iterator<Item = &'a PlayerHandle>) {
    let tick = u32::try_from(ctx.tick()).unwrap_or(u32::MAX - 1);
    if tick.is_multiple_of(EVERY) {
        show(ctx, players, &effect().frame(tick, &Anchor::default()));
    }
}

/// The steam burst of a swing: a ball of cloud that flies out from the player, seen by all.
pub fn burst<'a>(ctx: &mut Ctx, players: impl Iterator<Item = &'a PlayerHandle>, feet: Vec3) {
    let ball = patterns::sphere(Vec3::default(), 0.8, 48).unwrap_or_default();
    let cloud = Layer::new(ball, Particle::new("cloud")).motion(Motion::Outward(0.25));
    let heart = Anchor::at(feet + Vec3::new(0.0, 1.0, 0.0));
    show(ctx, players, &Effect::new().layer(cloud).frame(0, &heart));
}
