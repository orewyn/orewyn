//! Flower pots, where a plant goes in and a click takes it out again (`FlowerPotBlock`), and
//! how a decorated pot is placed.

use orewyn_shared::world::behaviour::{BlockUse, Held, Pos, Used};
use orewyn_shared::world::ticks::Reaction;

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;
use crate::vanilla::worldgen::features::State;

const EMPTY: &str = "minecraft:flower_pot";

pub(crate) struct FlowerPot;

impl Family for FlowerPot {}

/// A decorated pot faces the way that who places it looks.
pub(crate) struct DecoratedPot;

impl Family for DecoratedPot {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let facing = look::name(cx.look());
        Some(vec![(cx.pos, cx.w.with(cx.block()?, "facing", facing))])
    }
}

/// The pot with the item `item` in it. The azaleas are the two whose block is named apart.
fn potted(item: &str) -> String {
    let name = item.strip_prefix("minecraft:").unwrap_or(item);
    let bush = if name.ends_with("azalea") {
        "_bush"
    } else {
        ""
    };
    format!("minecraft:potted_{name}{bush}")
}

/// The item in a pot with a plant.
fn content(block: &str) -> Option<String> {
    let name = block.strip_prefix("minecraft:potted_")?;
    let name = name.strip_suffix("_bush").filter(|n| n.ends_with("azalea"));
    let name = name.or_else(|| block.strip_prefix("minecraft:potted_"))?;
    Some(format!("minecraft:{name}"))
}

/// What a click does to the block at `used.pos`, if it is a flower pot.
pub(crate) fn use_block(w: &World<'_>, used: &BlockUse<'_>) -> Used {
    let state = w.get(used.pos);
    if !w.is(state, "FlowerPotBlock") {
        return Used::NotMine;
    }
    let block = w.name(state);
    let states = &w.data.states;
    let plant = used
        .item
        .and_then(|item| states.default_state(&potted(item)));
    let done = |reaction, held| Used::Done { reaction, held };
    let set = |state| Reaction {
        blocks: vec![(used.pos, state)],
        ..Reaction::default()
    };
    if block == EMPTY {
        return match plant {
            Some(planted) => done(set(planted), Held::UseOne),
            // Whatever else is in the hand is not placed against the pot.
            None => done(Reaction::default(), Held::Keep),
        };
    }
    let empty = states.default_state(EMPTY);
    match (plant, empty, content(block)) {
        (None, Some(empty), Some(item)) => {
            let taken = Reaction {
                gives: vec![item],
                ..set(empty)
            };
            done(taken, Held::Keep)
        }
        _ => done(Reaction::default(), Held::Keep),
    }
}
