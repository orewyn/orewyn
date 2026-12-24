//! The dried ghast: in water it soaks up, step by step, and hatches a happy ghast; out of water
//! it dries again (`DriedGhastBlock`).

use orewyn_shared::world::behaviour::{Effect, Pos, Vary};
use orewyn_shared::world::ticks::{Reaction, TickPriority, TickRandom};

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;
use crate::vanilla::worldgen::features::State;

/// The ticks between two steps.
const STEP: u32 = 5000;
/// The level at which the next step hatches.
const SOAKED: u8 = 3;

pub(crate) struct DriedGhast;

fn step(w: &World<'_>, pos: Pos, state: State) -> Reaction {
    let level: u8 = w.prop(state, "hydration").parse().unwrap_or(0);
    let wet = w.prop(state, "waterlogged") == "true";
    let next = |level: u8| (pos, w.with(state, "hydration", &level.to_string()));
    let heard = |key| {
        let sound = w.data.sounds.named(key, 1.0, (1.0, Vary::No));
        sound.map(|s| (pos, Effect::Sound(s))).into_iter().collect()
    };
    if !wet {
        let drier = (level > 0).then(|| next(level - 1));
        return Reaction {
            blocks: drier.into_iter().collect(),
            ..Reaction::default()
        };
    }
    if level < SOAKED {
        return Reaction {
            blocks: vec![next(level + 1)],
            effects: heard("block.dried_ghast.transition"),
            ..Reaction::default()
        };
    }
    let [x, y, z] = pos.map(f64::from);
    let yaw = match w.prop(state, "facing") {
        "west" => 90.0,
        "north" => 180.0,
        "east" => 270.0,
        _ => 0.0,
    };
    let water = w.data.states.default_state("minecraft:water");
    Reaction {
        blocks: water.map(|s| (pos, s)).into_iter().collect(),
        spawns: vec![("happy_ghast", [x + 0.5, y, z + 0.5], yaw)],
        effects: heard("entity.ghastling.spawn"),
        ..Reaction::default()
    }
}

impl Family for DriedGhast {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let facing = look::name(cx.look().opposite());
        Some(vec![(cx.pos, cx.w.with(cx.block()?, "facing", facing))])
    }

    fn ticks_randomly(&self) -> bool {
        true
    }

    fn random_tick(&self, w: &World<'_>, pos: Pos, state: State, _: &mut TickRandom) -> Reaction {
        let wet = w.prop(state, "waterlogged") == "true";
        if !wet && w.prop(state, "hydration") == "0" {
            return Reaction::default();
        }
        // A tick that already waits is not added twice.
        Reaction {
            ticks: vec![(pos, STEP, TickPriority::Normal)],
            ..Reaction::default()
        }
    }

    fn scheduled_tick(
        &self,
        w: &World<'_>,
        pos: Pos,
        state: State,
        _: &mut TickRandom,
    ) -> Reaction {
        step(w, pos, state)
    }
}
