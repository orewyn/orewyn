//! Copper golem statues: a click changes the pose, and an axe wakes a golem that has not
//! weathered (`CopperGolemStatueBlock`).
//! Otherwise an axe scrapes or unwaxes it, and honeycomb waxes it, as any copper.

use orewyn_shared::world::behaviour::{BlockUse, Effect, Held, Pos, Used, Vary};
use orewyn_shared::world::ticks::Reaction;

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;
use crate::vanilla::worldgen::features::State;

/// The statue that wakes: neither weathered nor waxed.
const FRESH: &str = "minecraft:copper_golem_statue";
/// The poses in the order that clicks cycle them.
const POSES: [&str; 4] = ["standing", "sitting", "running", "star"];

pub(crate) struct Statue;

impl Family for Statue {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let facing = look::name(cx.look().opposite());
        Some(vec![(cx.pos, cx.w.with(cx.block()?, "facing", facing))])
    }
}

/// The golem that an axe wakes out of the statue at `pos`.
fn wake(w: &World<'_>, pos: Pos, state: State) -> Used {
    let water = w.prop(state, "waterlogged") == "true";
    let left = if water {
        w.data.states.default_state("minecraft:water")
    } else {
        Some(w.data.air)
    };
    let [x, y, z] = pos.map(f64::from);
    let yaw = match w.prop(state, "facing") {
        "west" => 90.0,
        "north" => 180.0,
        "east" => 270.0,
        _ => 0.0,
    };
    Used::Done {
        reaction: Reaction {
            blocks: left.map(|s| (pos, s)).into_iter().collect(),
            spawns: vec![("copper_golem", [x + 0.5, y, z + 0.5], yaw)],
            ..Reaction::default()
        },
        held: Held::Damage(1),
    }
}

pub(crate) fn use_block(w: &World<'_>, used: &BlockUse<'_>) -> Used {
    let state = w.get(used.pos);
    if !w.name(state).ends_with("copper_golem_statue") {
        return Used::NotMine;
    }
    if used.item.is_some_and(|i| i.ends_with("_axe")) {
        return if w.name(state) == FRESH {
            wake(w, used.pos, state)
        } else {
            Used::NotMine
        };
    }
    // Honeycomb waxes an unwaxed statue, and only changes the pose of a waxed one.
    let waxed = w.name(state).starts_with("minecraft:waxed_");
    if !waxed && used.item == Some("minecraft:honeycomb") {
        return Used::NotMine;
    }
    let now = w.prop(state, "copper_golem_pose");
    let at = POSES.iter().position(|p| *p == now).unwrap_or(0);
    let next = POSES[(at + 1) % POSES.len()];
    let sound = w
        .data
        .sounds
        .named("entity.copper_golem.become_statue", 1.0, (1.0, Vary::No));
    Used::Done {
        reaction: Reaction {
            blocks: vec![(used.pos, w.with(state, "copper_golem_pose", next))],
            effects: sound
                .map(|s| (used.pos, Effect::Sound(s)))
                .into_iter()
                .collect(),
            ..Reaction::default()
        },
        held: Held::Keep,
    }
}
