//! Lighting and putting out by hand: flint and steel and fire charges light fire, campfires and
//! candles, and an empty hand pinches a candle out.

use orewyn_shared::world::behaviour::{
    BlockUse, BlockView, Effect, Held, ItemUse, Pos, Side, Used,
};
use orewyn_shared::world::game_rules::TNT_EXPLODES;
use orewyn_shared::world::ticks::Reaction;

use super::can_light_air;
use crate::vanilla::blocks::level::World;

fn done(pos: Pos, state: u32, held: Held, sound: Option<Effect>) -> Used {
    let reaction = Reaction {
        effects: sound.into_iter().map(|s| (pos, s)).collect(),
        blocks: vec![(pos, state)],
        ..Reaction::default()
    };
    Used::Done { reaction, held }
}

/// The lit form of an unlit campfire, candle or candle cake that is not under water.
pub(in crate::vanilla::blocks::families) fn lit(w: &World<'_>, state: u32) -> Option<u32> {
    let lights = ["campfires", "candles", "candle_cakes"];
    let can = lights.iter().any(|tag| w.tagged(state, tag))
        && w.prop(state, "lit") == "false"
        && w.prop(state, "waterlogged") != "true";
    can.then(|| w.with(state, "lit", "true"))
}

/// Flint and steel or a fire charge on a block.
pub(crate) fn use_item(w: &World<'_>, used: &ItemUse<'_>) -> Used {
    let held = match used.item {
        "minecraft:flint_and_steel" => Held::Damage(1),
        "minecraft:fire_charge" => Held::UseOne,
        _ => return Used::NotMine,
    };
    let Some((pos, face, _)) = used.clicked else {
        return Used::NotMine;
    };
    let sound = w.data.sounds.used(used.item);
    let there = w.view.state(pos);
    if there.is_some_and(|s| w.is(s, "TntBlock")) {
        // Vanilla passes where TNT may not explode, and lights no fire beside it either.
        if !w.view.game_rules().bool(TNT_EXPLODES) {
            return Used::Refused;
        }
        let reaction = Reaction {
            effects: sound.into_iter().map(|s| (pos, s)).collect(),
            primes: vec![pos],
            ..Reaction::default()
        };
        return Used::Done { reaction, held };
    }
    if let Some(state) = there.and_then(|s| lit(w, s)) {
        return done(pos, state, held, sound);
    }
    let beside = face.from(pos);
    can_light_air(w, beside).map_or(Used::Refused, |fire| done(beside, fire, held, sound))
}

/// A small fireball on the face `face` of the block at `pos`: it primes TNT or lights a
/// campfire or a candle, and lights the air at that face too, all without a sound of its own.
pub(crate) fn burn(w: &World<'_>, pos: Pos, face: Side) -> Used {
    let there = w.view.state(pos);
    let tnt = there.is_some_and(|s| w.is(s, "TntBlock")) && w.view.game_rules().bool(TNT_EXPLODES);
    let beside = face.from(pos);
    let lit = there.and_then(|s| lit(w, s)).map(|s| (pos, s));
    let fire = can_light_air(w, beside).map(|s| (beside, s));
    Used::Done {
        reaction: Reaction {
            blocks: lit.into_iter().chain(fire).collect(),
            primes: tnt.then_some(pos).into_iter().collect(),
            ..Reaction::default()
        },
        held: Held::Keep,
    }
}

/// A gust of wind blows out a lit candle, on a cake too.
pub(crate) fn blow_out(w: &World<'_>, pos: Pos) -> Reaction {
    let state = BlockView::state(w.view, pos).filter(|&s| w.is(s, "AbstractCandleBlock"));
    let lit = state.filter(|&s| w.prop(s, "lit") == "true");
    Reaction {
        blocks: lit
            .map(|s| (pos, w.with(s, "lit", "false")))
            .into_iter()
            .collect(),
        ..Reaction::default()
    }
}

/// An empty hand on a lit candle, or on the candle of a cake.
pub(crate) fn use_block(w: &World<'_>, used: &BlockUse<'_>) -> Used {
    let Some(state) = BlockView::state(w.view, used.pos) else {
        return Used::NotMine;
    };
    let on_candle = !w.tagged(state, "candle_cakes") || used.cursor[1] > 0.5;
    if used.item.is_some()
        || !w.is(state, "AbstractCandleBlock")
        || w.prop(state, "lit") != "true"
        || !on_candle
    {
        return Used::NotMine;
    }
    done(used.pos, w.with(state, "lit", "false"), Held::Keep, None)
}
