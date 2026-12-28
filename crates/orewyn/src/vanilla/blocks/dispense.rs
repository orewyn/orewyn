//! What the dispense behaviours of vanilla do to the block in front of a dispenser.

use orewyn_shared::world::behaviour::{Dispensed, Effect, Held, ItemUse, Pos, Side, Used, Vary};
use orewyn_shared::world::ticks::Reaction;

use super::families;
use super::families::fluid;
use super::level::World;
use super::{look, transform};
use crate::vanilla::worldgen::features::flag;

/// What a player would click for the same effect.
fn click<'a>(dispensed: &Dispensed<'a>, pos: Pos, side: Side) -> ItemUse<'a> {
    ItemUse {
        shielded: false,
        item: dispensed.item,
        clicked: Some((pos, side, [0.5; 3])),
        eyes: pos.map(f64::from),
        yaw: 0.0,
        pitch: 0.0,
        reach: 1.0,
    }
}

/// A click on the block in front, from the side of the dispenser.
pub(super) fn on_front<'a>(dispensed: &Dispensed<'a>) -> ItemUse<'a> {
    let front = dispensed.facing.from(dispensed.from);
    click(dispensed, front, dispensed.facing.opposite())
}

/// `hives` says whether shears and bottles take the honey of a full hive.
pub(super) fn dispense(w: &World<'_>, dispensed: &Dispensed<'_>, hives: bool) -> Used {
    match dispensed.item {
        // Lights beside the clicked side: in front of the dispenser.
        "minecraft:flint_and_steel" => {
            let used = click(dispensed, dispensed.from, dispensed.facing);
            families::fire::ignite::use_item(w, &used)
        }
        // A dispenser shoots a fire charge, so only the hit of its fireball comes here.
        "minecraft:fire_charge" => {
            families::fire::ignite::burn(w, dispensed.from, dispensed.facing)
        }
        "minecraft:honeycomb" => transform::dispense(w, dispensed.facing.from(dispensed.from)),
        "minecraft:glowstone" => charge(w, dispensed.facing.from(dispensed.from)),
        item @ "minecraft:shears" if hives => {
            let front = dispensed.facing.from(dispensed.from);
            families::beehive::harvest(w, front, Some(item))
        }
        item @ "minecraft:glass_bottle" if hives => {
            bottle(w, dispensed.facing.from(dispensed.from), item)
        }
        "minecraft:glass_bottle" => fluid::bottle(w, dispensed.facing.from(dispensed.from)),
        "minecraft:shears" => Used::NotMine,
        "minecraft:potion" => mud(w, dispensed.facing.from(dispensed.from)),
        item if item.ends_with("shulker_box") => shulker(w, dispensed),
        item => fluid::dispense(w, item, dispensed.facing.from(dispensed.from)),
    }
}

/// A bottle takes the honey of a full hive, else water, which stays.
fn bottle(w: &World<'_>, front: Pos, item: &str) -> Used {
    match families::beehive::harvest(w, front, Some(item)) {
        Used::NotMine => fluid::bottle(w, front),
        used => used,
    }
}

/// A bottle of water turns dirt into mud: the blocks of `#minecraft:convertible_to_mud`.
///
/// `ponytail:` no splash particles. Upgrade path: a particle effect for providers.
fn mud(w: &World<'_>, front: Pos) -> Used {
    let name = w.name(w.get(front));
    let dirt = [
        "minecraft:dirt",
        "minecraft:coarse_dirt",
        "minecraft:rooted_dirt",
    ];
    let mud = w.data.states.default_state("minecraft:mud");
    let (true, Some(mud)) = (dirt.contains(&name), mud) else {
        return Used::Refused;
    };
    let sound = w
        .data
        .sounds
        .named("item.bottle.empty", 1.0, (1.0, Vary::No));
    Used::Done {
        reaction: Reaction {
            blocks: vec![(front, mud)],
            effects: sound
                .into_iter()
                .map(|s| (front, Effect::Sound(s)))
                .collect(),
            ..Reaction::default()
        },
        held: Held::Becomes("minecraft:glass_bottle".to_owned()),
    }
}

/// Glowstone charges the respawn anchor in front.
fn charge(w: &World<'_>, front: Pos) -> Used {
    let state = w.get(front);
    let charges = w.prop(state, "charges").parse::<u8>();
    let (true, Ok(charges @ 0..4)) = (w.name(state) == "minecraft:respawn_anchor", charges) else {
        return Used::Refused;
    };
    let sound = w
        .data
        .sounds
        .named("block.respawn_anchor.charge", 1.0, (1.0, Vary::No));
    let next = w.with(state, "charges", &(charges + 1).to_string());
    Used::Done {
        reaction: Reaction {
            blocks: vec![(front, next)],
            effects: sound
                .into_iter()
                .map(|s| (front, Effect::Sound(s)))
                .collect(),
            ..Reaction::default()
        },
        held: Held::UseOne,
    }
}

/// A shulker box is placed in front: it opens up from the floor, or the way the dispenser
/// faces where there is air below.
fn shulker(w: &World<'_>, dispensed: &Dispensed<'_>) -> Used {
    let front = dispensed.facing.from(dispensed.from);
    let there = w.get(front);
    let Some(state) = w.data.states.default_state(dispensed.item) else {
        return Used::NotMine;
    };
    if !w.flag(there, flag::REPLACEABLE) {
        return Used::Refused;
    }
    let below = w.name(w.get(Side::Down.from(front)));
    let facing = if below.ends_with("air") {
        dispensed.facing
    } else {
        Side::Up
    };
    Used::Done {
        reaction: Reaction {
            blocks: vec![(front, w.with(state, "facing", look::name(facing)))],
            effects: w
                .data
                .sounds
                .place(state, &w.data.states)
                .map(|s| (front, Effect::Sound(s)))
                .into_iter()
                .collect(),
            ..Reaction::default()
        },
        held: Held::UseOne,
    }
}
