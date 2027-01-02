//! `tie <who> <to>`, `tie-for <by> <who> <to>`, `any untie <who>`, `leads`, `lengths` and
//! `springs`: the leash calls of `host:entities`.

use alloc::format;
use alloc::vec::Vec;

use orewyn::cmd::Entity;
use orewyn::entities::{Leash, LeashEnd};
use orewyn::prelude::*;

/// Ties each of `who` to the first of `to`, in the name of the first of `by`.
pub fn tie(ctx: &mut Ctx, who: &[Entity], to: &[Entity], by: &[Entity]) -> Result<(), Error> {
    let Some(to) = to.first() else {
        return Ok(());
    };
    let by = by.first().map(|b| b.uuid);
    who.iter()
        .try_for_each(|one| ctx.set_leash_any(one.uuid, to.uuid, by))
}

/// How far from a point `leads` and the springs look.
const NEAR: f64 = 64.0;

/// `leads <who>`: tells each player of `who` what they lead.
pub fn leads(ctx: &mut Ctx, who: &[Entity]) -> Result<(), Error> {
    let world = ctx.world("orewyn:world")?;
    who.iter().try_for_each(|one| {
        let Some(player) = one.player else {
            return Ok(());
        };
        let leashes = ctx.leashes_near(world, one.position, NEAR)?;
        let mut led: Vec<&str> = leashes
            .iter()
            .filter(|l| l.holder.uuid == one.uuid)
            .map(|l| l.held.kind.as_str())
            .collect();
        led.sort_unstable();
        ctx.tell(player, &format!("leads {}", led.join(",")))
    })
}

/// `lengths <who> <to> <snap> <elastic>`: the leash of each of `who` gets them while the first
/// of `to` holds it. An `elastic` of 0 never pulls.
pub fn lengths(
    ctx: &mut Ctx,
    who: &[Entity],
    to: &[Entity],
    (snap, elastic): (f32, f32),
) -> Result<(), Error> {
    let Some(to) = to.first() else {
        return Ok(());
    };
    let elastic = (elastic > 0.0).then_some(elastic);
    who.iter()
        .try_for_each(|one| ctx.set_leash_lengths_any(one.uuid, to.uuid, snap, elastic))
}

/// The corners of the four leashes, as shares of the width and height of each end.
const CORNERS: [[f64; 3]; 4] = [
    [-0.5, 0.5, 0.5],
    [-0.5, 0.5, -0.5],
    [0.5, 0.5, -0.5],
    [0.5, 0.5, 0.5],
];
/// How long each of the four is before it pulls.
const SLACK: f64 = 10.0;

fn corner(end: &LeashEnd, [x, y, z]: [f64; 3]) -> [f64; 3] {
    let yaw = -f64::from(end.yaw).to_radians();
    let (sin, cos) = (libm::sin(yaw), libm::cos(yaw));
    let (x, z) = (x * f64::from(end.width), z * f64::from(end.width));
    let up = y * f64::from(end.height);
    let at = <[f64; 3]>::from(end.position);
    [at[0] + x * cos + z * sin, at[1] + up, at[2] + z * cos - x * sin]
}

/// The speed that vanilla's four springs add in a tick, if any of them pulls.
fn pull(leash: &Leash) -> Option<[f64; 3]> {
    let (held, holder) = (&leash.held, &leash.holder);
    let speed = <[f64; 3]>::from(held.velocity);
    let holds = <[f64; 3]>::from(holder.velocity);
    let mut force = [0.0; 3];
    let mut pulls = false;
    for at in CORNERS {
        let (from, to) = (corner(held, at), corner(holder, at));
        let apart: [f64; 3] = core::array::from_fn(|a| to[a] - from[a]);
        let length = libm::sqrt(apart.iter().map(|d| d * d).sum());
        if length < SLACK {
            continue;
        }
        let stretch = apart.map(|d| d / length * (length - SLACK));
        // One that already moves along is pulled less.
        let along = (0..3).map(|a| speed[a] * stretch[a]).sum::<f64>() >= 0.0;
        let share = if along { 0.3 } else { 1.0 } / 4.0;
        force = core::array::from_fn(|a| force[a] + stretch[a] * share);
        pulls = true;
    }
    let give = [0.8, 0.2, 0.8];
    pulls.then(|| core::array::from_fn(|a| force[a] * give[a] + (holds[a] - speed[a]) * 0.11))
}

/// Hangs what a happy ghast holds from four springs, in place of the kernel's pull.
pub fn springs(ctx: &mut Ctx, world: WorldHandle, at: [f64; 3]) -> Result<(), Error> {
    for leash in ctx.leashes_near(world, at, NEAR)? {
        if leash.holder.kind != "happy_ghast" {
            continue;
        }
        let (held, holder) = (leash.held.uuid, leash.holder.uuid);
        ctx.set_leash_lengths_any(held, holder, 16.0, None)?;
        if let Some(pull) = pull(&leash) {
            let speed = <[f64; 3]>::from(leash.held.velocity);
            ctx.push_any(held, core::array::from_fn(|a| speed[a] + pull[a]))?;
        }
    }
    Ok(())
}
