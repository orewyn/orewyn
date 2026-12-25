//! Whether a spawner's mob may appear at a place: the checks of `BaseSpawner.serverTick`.

use orewyn_shared::world::spawning::{Cycle, SpawnView};
use orewyn_shared::world::ticks::TickRandom;

use super::VanillaSpawning;
use super::place::Place;
use crate::vanilla::worldgen::math::java::d2i;
use crate::vanilla::worldgen::random::LegacyRandom;

const SALT: u64 = 0x0073_7061_776e_6572;

pub(super) fn allows(
    spawning: &VanillaSpawning,
    view: &dyn SpawnView,
    cycle: &Cycle<'_>,
    kind: &str,
    feet: [f64; 3],
    custom: bool,
) -> bool {
    // A type that never spawns by itself has no rules to ask.
    let Some(kind) = spawning.data.kind(kind) else {
        return true;
    };
    let place = Place {
        spawning,
        view,
        cycle,
        pos: feet.map(|c| d2i(c.floor())),
        spawner: true,
    };
    if place.collides(kind, feet) || !place.fits(kind, feet) {
        return false;
    }
    let [x, y, z] = feet.map(f64::to_bits);
    let seed = cycle.seed.cast_unsigned();
    let mut mixed = TickRandom::new(&[seed, cycle.tick, SALT, x, y, z]);
    let mut random = LegacyRandom::new(mixed.next_u64().cast_signed());
    custom || (place.allows(kind, &mut random) && place.liked(kind))
}
