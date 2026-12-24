//! The dragon egg jumps away from a hand that clicks or punches it (`DragonEggBlock.teleport`).

use orewyn_shared::world::behaviour::{Effect, Pos};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use crate::vanilla::blocks::level::World;

/// How often it looks for a free place.
const TRIES: u32 = 1000;
/// How far it jumps sideways and up or down, less one.
const ACROSS: u32 = 16;
const UP: u32 = 8;
/// The level event of the particles along the way.
const TRAIL: i32 = 2015;

/// The offset of one try: the difference of two rolls, so small jumps are likelier.
fn offset(random: &mut TickRandom, bound: u32) -> i32 {
    let one = i32::try_from(random.next_below(bound)).unwrap_or(0);
    let other = i32::try_from(random.next_below(bound)).unwrap_or(0);
    one - other
}

/// Moves the egg at `pos`, if it is one and finds a place.
pub(crate) fn teleport(w: &World<'_>, pos: Pos, random: &mut TickRandom) -> Option<Reaction> {
    let egg = w.get(pos);
    if !w.is(egg, "DragonEggBlock") {
        return None;
    }
    let [x, y, z] = pos;
    let target = (0..TRIES).find_map(|_| {
        let at = [
            x + offset(random, ACROSS),
            y + offset(random, UP),
            z + offset(random, ACROSS),
        ];
        let below = [at[0], at[1] - 1, at[2]];
        let free = w.view.state(at) == Some(w.data.air);
        let held = w.view.state(below).is_some_and(|s| s != w.data.air);
        (free && held).then_some(at)
    })?;
    // Vanilla packs the offset for the client's particles.
    let shifted = |a: i32, b: i32, by: i32| (b - a + by) & 0xff;
    let data = shifted(x, target[0], 128) << 16
        | shifted(y, target[1], 128) << 8
        | shifted(z, target[2], 128);
    let trail = Effect::Level { event: TRAIL, data };
    Some(Reaction {
        blocks: vec![(target, egg), (pos, w.data.air)],
        effects: vec![(pos, trail)],
        ..Reaction::default()
    })
}
