//! The skyport's staff: three player NPCs from `orewyn::satchel::npc`, who turn to
//! look at a player who comes near.

use orewyn::satchel::geom::Vec3;
use orewyn::satchel::npc::{EYE_HEIGHT, Npc};
use orewyn::prelude::*;

use crate::layout::{SPAWN, STAFF};

/// How near a player comes before a member of staff looks over.
const NOTICE: f64 = 8.0;
/// How often they look around, in ticks.
const EVERY: u64 = 4;

/// Spawns the staff, or turns them: each looks at the nearest player in reach,
/// and back at its post when none is near.
pub fn tick<'a>(
    ctx: &mut Ctx,
    world: WorldHandle,
    players: impl Iterator<Item = &'a Vec3> + Clone,
) {
    if !ctx.tick().is_multiple_of(EVERY) {
        return;
    }
    let home = Vec3::new(SPAWN[0], SPAWN[1] + EYE_HEIGHT, SPAWN[2]);
    for (number, (name, at)) in (1..).zip(STAFF) {
        let nearest = players
            .clone()
            .map(|feet| (at.distance(*feet), *feet))
            .filter(|(away, _)| *away <= NOTICE)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let target = nearest.map_or(home, |(_, feet)| feet + Vec3::new(0.0, EYE_HEIGHT, 0.0));
        if let Err(e) = ctx.spawn_npc(world, number, &Npc::new(name, at).looking_at(target)) {
            ctx.warn(&alloc::format!("{name}: {e}"));
        }
    }
}
