//! Beehives and bee nests: full of honey, they give combs to shears and honey to a bottle
//! (`BeehiveBlock`).
//!
//! The bees inside are the kernel's (`kernel/hives`).
//!
//! `ponytail:` a harvest angers no bee, with smoke or without. Upgrade path: issue 810.

use orewyn_shared::world::behaviour::{BlockUse, Effect, Held, Pos, Used, Vary};
use orewyn_shared::world::ticks::Reaction;

use crate::vanilla::blocks::family::{Family, Place};
use crate::vanilla::blocks::level::World;
use crate::vanilla::blocks::look;
use crate::vanilla::worldgen::features::State;

/// The combs that shears cut out of a full hive.
const COMBS: usize = 3;

pub(crate) struct Beehive;

impl Family for Beehive {
    fn place(&self, cx: &Place<'_>) -> Option<Vec<(Pos, State)>> {
        let facing = look::name(cx.look().opposite());
        Some(vec![(cx.pos, cx.w.with(cx.block()?, "facing", facing))])
    }
}

/// Takes the honey of the full hive at `pos` with `item`; `NotMine` for anything else.
pub(crate) fn harvest(w: &World<'_>, pos: Pos, item: Option<&str>) -> Used {
    let state = w.get(pos);
    if !w.is(state, "BeehiveBlock") || w.prop(state, "honey_level") != "5" {
        return Used::NotMine;
    }
    let (key, held, spills) = match item {
        Some("minecraft:shears") => {
            let combs = vec![(pos, "minecraft:honeycomb".to_owned()); COMBS];
            ("block.beehive.shear", Held::Damage(1), combs)
        }
        Some("minecraft:glass_bottle") => {
            let honey = Held::Becomes("minecraft:honey_bottle".to_owned());
            ("item.bottle.fill", honey, Vec::new())
        }
        _ => return Used::NotMine,
    };
    let sound = w.data.sounds.named(key, 1.0, (1.0, Vary::No));
    Used::Done {
        reaction: Reaction {
            blocks: vec![(pos, w.with(state, "honey_level", "0"))],
            effects: sound.map(|s| (pos, Effect::Sound(s))).into_iter().collect(),
            spills,
            ..Reaction::default()
        },
        held,
    }
}

pub(crate) fn use_block(w: &World<'_>, used: &BlockUse<'_>) -> Used {
    harvest(w, used.pos, used.item)
}
