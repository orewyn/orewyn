//! Potent sulfur: vanilla's `PotentSulfurBlock`. Under water it gives off a noxious gas, and
//! on magma or lava it is the root of a geyser.

use orewyn_shared::world::behaviour::{Effect, Pos, Side, Sound, Vary};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::sounds::Sounds;
use crate::vanilla::worldgen::features::{State, flag};

/// The most water above the block that still has a vent.
const DEPTH: i32 = 4;
/// Keeps the countdowns apart from other random numbers.
const SALT: u64 = 0x5017;

pub(crate) struct PotentSulfur;

/// Whether a geyser of the state is erupting.
fn erupts(w: &World<'_>, state: State) -> bool {
    matches!(
        w.prop(state, "potent_sulfur_state"),
        "erupting" | "continuous"
    )
}

/// The sound of a geyser that starts, at full volume.
fn roar(sounds: &Sounds) -> Option<Sound> {
    let [id, ..] = *sounds.toggles.get("minecraft:potent_sulfur")?;
    Some(Sound {
        id,
        volume: 1.0,
        pitch: 1.0,
        vary: Vary::No,
    })
}

/// The block event of a geyser that starts: the client times its plume and its sounds from it.
pub(crate) fn starts(w: &World<'_>, sounds: &Sounds, old: State, new: State) -> Option<Effect> {
    let [.., block] = *sounds.toggles.get("minecraft:potent_sulfur")?;
    (erupts(w, new) && !erupts(w, old)).then_some(Effect::Block {
        action: 0,
        param: 0,
        block,
    })
}

/// The state that the blocks above and below give a block that is `now`.
fn of(w: &World<'_>, pos: Pos, now: State) -> State {
    let below = w.get(Side::Down.from(pos));
    let lava = w.tagged(below, "causes_continuous_geyser_eruptions");
    let next = if !w.water_source(Side::Up.from(pos)) {
        "dry"
    } else if lava && w.flag(below, flag::FLUID_SOURCE) {
        "continuous"
    } else if w.tagged(below, "causes_periodic_geyser_eruptions") {
        if w.prop(now, "potent_sulfur_state") == "erupting" {
            "erupting"
        } else {
            "dormant"
        }
    } else {
        "wet"
    };
    w.with(now, "potent_sulfur_state", next)
}

/// How deep the water is from `pos` to its vent; `None` where the column is shut or too deep.
fn depth(w: &World<'_>, pos: Pos) -> Option<i32> {
    let mut at = pos;
    for depth in 0..=DEPTH {
        at = Side::Up.from(at);
        let state = w.get(at);
        let open = w.data.shapes.of(state).is_empty();
        if w.water_source(at) && open {
            continue;
        }
        return (open || state == w.data.air).then_some(depth);
    }
    None
}

/// The seconds that a geyser stays dormant or erupts.
// ponytail: vanilla draws them from the world seed, which a provider does not see; these are
// drawn from the position alone. Upgrade path: the seed in `BlockView`.
fn countdown(pos: Pos, depth: i32, erupting: bool) -> u32 {
    let [x, y, z] = pos.map(|v| i64::from(v).cast_unsigned());
    let mut random = TickRandom::new(&[SALT, x, y, z, u64::from(erupting)]);
    let deeper = u32::try_from(depth - 1).unwrap_or(0);
    if erupting {
        deeper + 1 + random.next_below(2)
    } else {
        10 * deeper + 15 + random.next_below(16)
    }
}

impl Family for PotentSulfur {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        Some(vec![(cx.pos, of(&cx.w, cx.pos, cx.block()?))])
    }

    fn update(&self, w: &World<'_>, pos: Pos, state: State, _: Side, _: State) -> State {
        of(w, pos, state)
    }

    fn tick_after_update(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
    ) -> Option<(u32, TickPriority)> {
        let erupting = match w.prop(state, "potent_sulfur_state") {
            "dormant" => false,
            "erupting" => true,
            _ => return None,
        };
        let seconds = countdown(pos, depth(w, pos)?, erupting);
        Some((seconds * 20, TickPriority::Normal))
    }

    fn scheduled_tick(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
        _: &mut TickRandom,
    ) -> Reaction {
        let next = match w.prop(state, "potent_sulfur_state") {
            "dormant" => "erupting",
            "erupting" => "dormant",
            _ => return Reaction::default(),
        };
        let sound = roar(&w.data.sounds).filter(|_| next == "erupting");
        Reaction {
            blocks: vec![(pos, w.with(state, "potent_sulfur_state", next))],
            effects: sound.into_iter().map(|s| (pos, Effect::Sound(s))).collect(),
            ..Reaction::default()
        }
    }
}
