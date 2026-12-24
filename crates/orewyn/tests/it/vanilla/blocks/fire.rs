//! What fire and lava can do in one tick, against the rules of vanilla 26.4.1. Their random
//! numbers are not vanilla's, so a test collects the outcomes of many ticks.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::collections::BTreeSet;

use crate::vanilla::blocks::world::{Flat, Rules};
use orewyn_shared::world::behaviour::{
    BlockBehaviour, BlockUse, Held, ItemFacts, ItemUse, Pos, Side, Used,
};
use orewyn_shared::world::ticks::{Cause, Reaction, TickRandom};

const AT: Pos = [0, 64, 0];
const EAST: Pos = [1, 64, 0];
const HIGH: Pos = [0, 70, 0];

/// The states that the changes of many ticks can set, as `(position, state)`.
fn outcomes(tick: impl Fn(&mut TickRandom) -> Reaction) -> BTreeSet<(Pos, u32)> {
    (0..4000)
        .flat_map(|seed| {
            let reaction = tick(&mut TickRandom::new(&[seed]));
            let changes = reaction.changes.into_iter().flat_map(|c| {
                // Wool at `EAST` is the only fuel that is a target; the rest is air.
                let burns = c.blocks[0].0 == EAST;
                let cause = if burns { Cause::Burn } else { Cause::Ignite };
                assert_eq!(c.cause, cause);
                c.blocks
            });
            reaction.blocks.into_iter().chain(changes)
        })
        .collect()
}

fn fire_tick(rules: &Rules, world: &Flat, at: Pos) -> impl Fn(&mut TickRandom) -> Reaction {
    let state = world.set[&at];
    move |random| rules.blocks.scheduled_tick(world, at, state, random)
}

#[test]
fn fire_burns_wool_and_catches_beside_it() {
    let rules = Rules::load();
    let world = rules.world(&[(AT, "fire"), (EAST, "white_wool")]);
    let got = outcomes(fire_tick(&rules, &world, AT));
    let air = rules.state("air");
    assert!(got.contains(&(EAST, air)), "wool burns out");
    assert!(
        got.contains(&(EAST, rules.state("fire[age=0]"))),
        "wool turns to fire"
    );
    assert!(
        got.contains(&([1, 65, 0], rules.state("fire[age=0]"))),
        "fire catches on top"
    );
    assert!(
        got.contains(&(AT, rules.state("fire[age=1]"))),
        "the flame ages"
    );
}

#[test]
fn stone_neither_burns_nor_catches() {
    let rules = Rules::load();
    let world = rules.world(&[(AT, "fire"), (EAST, "stone")]);
    let got = outcomes(fire_tick(&rules, &world, AT));
    assert!(got.iter().all(|(pos, _)| *pos == AT), "{got:?}");
}

#[test]
fn an_old_flame_without_fuel_dies_but_not_on_netherrack() {
    let rules = Rules::load();
    let air = rules.state("air");
    let world = rules.world(&[(AT, "fire[age=4]")]);
    assert!(outcomes(fire_tick(&rules, &world, AT)).contains(&(AT, air)));
    let world = rules.world(&[(AT, "fire[age=15]"), ([0, 63, 0], "netherrack")]);
    assert!(!outcomes(fire_tick(&rules, &world, AT)).contains(&(AT, air)));
}

#[test]
fn fire_in_the_air_without_fuel_goes_out() {
    let rules = Rules::load();
    let world = rules.world(&[(HIGH, "fire")]);
    let got = outcomes(fire_tick(&rules, &world, HIGH));
    assert_eq!(got, BTreeSet::from([(HIGH, rules.state("air"))]));
}

#[test]
fn a_ticking_flame_asks_for_the_next_tick_in_30_to_39() {
    let rules = Rules::load();
    let world = rules.world(&[(AT, "fire")]);
    let tick = fire_tick(&rules, &world, AT);
    for seed in 0..100 {
        let ticks = tick(&mut TickRandom::new(&[seed])).ticks;
        assert!(matches!(ticks[..], [(AT, 30..=39, _)]), "{ticks:?}");
    }
    let (delay, _) = rules
        .blocks
        .tick_after_update(&world, AT, rules.state("fire"))
        .unwrap();
    assert!((30..=39).contains(&delay));
}

#[test]
fn lava_sets_wood_alight_above_itself() {
    let rules = Rules::load();
    let lava = rules.state("lava");
    let world = rules.world(&[(AT, "lava"), ([0, 66, 0], "oak_planks")]);
    assert!(rules.blocks.ticks_randomly(lava));
    let got = outcomes(|random| rules.blocks.random_tick(&world, AT, lava, random));
    assert!(
        got.contains(&([0, 65, 0], rules.state("fire[up=true]"))),
        "{got:?}"
    );
    let world = rules.world(&[(AT, "lava"), ([0, 66, 0], "stone")]);
    let got = outcomes(|random| rules.blocks.random_tick(&world, AT, lava, random));
    assert!(got.is_empty(), "{got:?}");
}

/// What a player's click with `item` on the top of `pos` does.
fn click(rules: &Rules, world: &Flat, item: &str, pos: Pos) -> Used {
    let used = ItemUse {
        item,
        clicked: Some((pos, Side::Up, [0.5, 1.0, 0.5])),
        eyes: [0.5, 66.0, 0.5],
        yaw: 0.0,
        pitch: 45.0,
        reach: 4.5,
        shielded: false,
    };
    rules
        .blocks
        .use_item(world, &used, &mut TickRandom::new(&[0]))
}

fn set(used: Used) -> (Pos, u32, Held) {
    match used {
        Used::Done { reaction, held } => (reaction.blocks[0].0, reaction.blocks[0].1, held),
        other => panic!("{other:?}"),
    }
}

#[test]
fn flint_and_steel_lights_fire_soul_fire_candles_and_campfires() {
    let rules = Rules::load();
    let world = rules.world(&[
        (EAST, "soul_sand"),
        ([2, 64, 0], "candle"),
        ([3, 64, 0], "campfire[lit=false]"),
        ([4, 64, 0], "candle[waterlogged=true]"),
    ]);
    let flint = |pos| set(click(&rules, &world, "minecraft:flint_and_steel", pos));
    let damage = Held::Damage(1);
    assert_eq!(flint([0, 63, 0]), (AT, rules.state("fire"), damage.clone()));
    assert_eq!(
        flint(EAST),
        ([1, 65, 0], rules.state("soul_fire"), damage.clone())
    );
    let candle = rules.state("candle[lit=true]");
    assert_eq!(flint([2, 64, 0]), ([2, 64, 0], candle, damage.clone()));
    let campfire = rules.state("campfire[lit=true]");
    assert_eq!(flint([3, 64, 0]), ([3, 64, 0], campfire, damage));
    // A candle under water stays dark, and fire starts above it only where it can stand.
    let wet = click(&rules, &world, "minecraft:flint_and_steel", [4, 64, 0]);
    assert_eq!(wet, Used::Refused);
    let charge = set(click(&rules, &world, "minecraft:fire_charge", [0, 63, 0]));
    assert_eq!(charge.2, Held::UseOne);
}

#[test]
fn an_empty_hand_puts_a_candle_out() {
    let rules = Rules::load();
    let world = rules.world(&[(AT, "candle[lit=true]")]);
    let used = BlockUse {
        hungry: false,
        pos: AT,
        face: Side::Up,
        cursor: [0.5, 0.4, 0.5],
        item: None,
        eyes: [0.5, 66.0, 0.5],
        yaw: 0.0,
        pitch: 45.0,
        facts: ItemFacts::default(),
    };
    let random = &mut TickRandom::new(&[0]);
    let out = set(rules.blocks.use_block(&world, &used, random));
    assert_eq!(out, (AT, rules.state("candle"), Held::Keep));
}
