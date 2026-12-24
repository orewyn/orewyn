//! Eyeblossoms, in the ground and in a flower pot, which open at night and close by day
//! (`EyeblossomBlock` and `FlowerPotBlock`).

use orewyn_shared::world::behaviour::{Effect, Pos, Vary};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use crate::vanilla::blocks::family::Family;
use crate::vanilla::blocks::level::World;
use crate::vanilla::worldgen::features::State;

/// What differs between a flower that opens and one that closes: how it is after the change.
struct Turned {
    block: &'static str,
    potted: &'static str,
    /// The color of the particle.
    color: u32,
    /// The sound of the flower that a random tick turns, and of each that follows it.
    sounds: [&'static str; 2],
}

const OPEN: Turned = Turned {
    block: "minecraft:open_eyeblossom",
    potted: "minecraft:potted_open_eyeblossom",
    color: 0x00FC_7812,
    sounds: ["block.eyeblossom.open_long", "block.eyeblossom.open"],
};

const CLOSED: Turned = Turned {
    block: "minecraft:closed_eyeblossom",
    potted: "minecraft:potted_closed_eyeblossom",
    color: 0x005F_5F5F,
    sounds: ["block.eyeblossom.close_long", "block.eyeblossom.close"],
};

/// How far the flowers that follow one that turned can be, on each axis.
const NEAR: [i32; 3] = [3, 2, 3];

/// Whether the state is a flower pot with an eyeblossom in it.
pub(crate) fn potted(w: &World<'_>, state: State) -> bool {
    let name = w.name(state);
    name == OPEN.potted || name == CLOSED.potted
}

/// What the flower of `state` turns into now, if the time of day asks for the other one.
fn due(w: &World<'_>, state: State) -> Option<&'static Turned> {
    let name = w.name(state);
    let open = name == OPEN.block || name == OPEN.potted;
    let want = w.view.eyeblossom_open()?;
    (want != open).then_some(if want { &OPEN } else { &CLOSED })
}

/// A number from 0 to 1, without 1.
#[allow(
    clippy::cast_precision_loss,
    reason = "53 bits fit in a double exactly"
)]
fn unit(random: &mut TickRandom) -> f64 {
    (random.next_u64() >> 11) as f64 / (1_u64 << 53) as f64
}

/// The particle that rises from a flower that turned.
fn trail(pos: Pos, color: u32, random: &mut TickRandom) -> Effect {
    let reach = 0.5 + unit(random);
    let toward = [unit(random) - 0.5, unit(random) + 1.0, unit(random) - 0.5];
    let mut target = pos.map(|v| f64::from(v) + 0.5);
    for (at, by) in target.iter_mut().zip(toward) {
        *at += by * reach;
    }
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "from 10 to 30, as vanilla casts it"
    )]
    let ticks = (20.0 * reach) as u32;
    Effect::Trail {
        target,
        color,
        ticks,
    }
}

/// The block at `pos` becomes `block`, with the particle and the sound.
fn turn(
    w: &World<'_>,
    pos: Pos,
    block: &str,
    color: u32,
    sound: &str,
    random: &mut TickRandom,
) -> Reaction {
    let Some(next) = w.data.states.default_state(block) else {
        return Reaction::default();
    };
    let mut effects = vec![(pos, trail(pos, color, random))];
    let heard = w.data.sounds.named(sound, 1.0, (1.0, Vary::No));
    effects.extend(heard.map(|s| (pos, Effect::Sound(s))));
    Reaction {
        blocks: vec![(pos, next)],
        effects,
        ..Reaction::default()
    }
}

/// The random tick of a potted eyeblossom, which no flower follows.
pub(crate) fn turn_potted(
    w: &World<'_>,
    pos: Pos,
    state: State,
    random: &mut TickRandom,
) -> Reaction {
    due(w, state).map_or_else(Reaction::default, |to| {
        turn(w, pos, to.potted, to.color, to.sounds[0], random)
    })
}

/// The ticks of the flowers near `pos` that are still as this one was: the farther, the later.
fn followers(
    w: &World<'_>,
    pos: Pos,
    was: State,
    random: &mut TickRandom,
) -> Vec<(Pos, u32, TickPriority)> {
    let [dx, dy, dz] = NEAR;
    let mut ticks = Vec::new();
    for x in -dx..=dx {
        for y in -dy..=dy {
            for z in -dz..=dz {
                let at = [pos[0] + x, pos[1] + y, pos[2] + z];
                if at == pos || w.view.state(at) != Some(was) {
                    continue;
                }
                let far = f64::from(x * x + y * y + z * z).sqrt();
                #[allow(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "at most 47, as vanilla casts it"
                )]
                let [first, last] = [(far * 5.0) as u32, (far * 10.0) as u32];
                let delay = first + random.next_below(last - first + 1);
                ticks.push((at, delay, TickPriority::Normal));
            }
        }
    }
    ticks
}

pub(crate) struct Eyeblossom;

impl Eyeblossom {
    /// Turns the flower if it is time, with the sound `sound` of the two.
    fn change(
        w: &World<'_>,
        pos: Pos,
        state: State,
        sound: usize,
        random: &mut TickRandom,
    ) -> Reaction {
        due(w, state).map_or_else(Reaction::default, |to| {
            let turned = turn(w, pos, to.block, to.color, to.sounds[sound], random);
            Reaction {
                ticks: followers(w, pos, state, random),
                ..turned
            }
        })
    }
}

impl Family for Eyeblossom {
    fn ticks_randomly(&self) -> bool {
        true
    }

    fn random_tick(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
        random: &mut TickRandom,
    ) -> Reaction {
        Self::change(w, pos, state, 0, random)
    }

    fn scheduled_tick(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
        random: &mut TickRandom,
    ) -> Reaction {
        Self::change(w, pos, state, 1, random)
    }
}
