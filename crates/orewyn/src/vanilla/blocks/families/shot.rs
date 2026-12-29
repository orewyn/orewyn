//! What a projectile does to the block that it hits: it primes TNT, lights a candle, breaks a
//! chorus flower or dripstone, or makes amethyst chime.

use orewyn_shared::world::behaviour::{Effect, HitBy, Pos, Vary};
use orewyn_shared::world::ticks::Reaction;

use super::fire::ignite::lit;
use crate::vanilla::blocks::level::World;

/// Vanilla's `#impact_projectiles`, of those that the server flies, which break blocks.
const BREAKS: [&str; 8] = [
    "arrow",
    "trident",
    "snowball",
    "ice_ball",
    "egg",
    "small_fireball",
    "wind_charge",
    "firework_rocket",
];

/// The least speed at which a trident breaks dripstone.
const SHATTERS: f64 = 0.6;

pub(crate) fn struck(w: &World<'_>, pos: Pos, by: &HitBy<'_>) -> Reaction {
    let mut reaction = Reaction::default();
    let Some(state) = w.view.state(pos) else {
        return reaction;
    };
    let may_break = by.may_interact && by.breaks_blocks && BREAKS.contains(&by.kind);
    if w.is(state, "TntBlock") {
        if by.burns && by.may_interact {
            reaction.primes.push(pos);
        }
    } else if w.is(state, "AbstractCandleBlock") {
        let lit = lit(w, state).filter(|_| by.burns);
        reaction.blocks.extend(lit.map(|state| (pos, state)));
    } else if w.is(state, "ChorusFlowerBlock") {
        if may_break {
            reaction.breaks.push(pos);
        }
    } else if w.is(state, "SpeleothemBlock") {
        if may_break && by.kind == "trident" && by.speed > SHATTERS {
            reaction.breaks.push(pos);
        }
    } else if w.is(state, "AmethystBlock") || w.is(state, "AmethystClusterBlock") {
        let sounds = &w.data.sounds;
        let pitch = (0.5, Vary::Up(1.2));
        let chime = sounds.named("block.amethyst_block.chime", 1.0, pitch);
        let chime = chime.map(|sound| (pos, Effect::Sound(sound)));
        reaction.effects.extend(chime);
    }
    reaction
}
