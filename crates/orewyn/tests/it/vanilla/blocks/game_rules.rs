//! What the game rules change in the behaviour of blocks and fluids.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn_shared::world::behaviour::{BlockBehaviour, Pos};
use orewyn_shared::world::game_rules::{
    FIRE_SPREAD_RADIUS_AROUND_PLAYER, GameRule, LAVA_SOURCE_CONVERSION, RuleValue, SPREAD_VINES,
    WATER_SOURCE_CONVERSION,
};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use crate::vanilla::blocks::world::{Flat, Rules};

/// The flowing block between two sources.
const BETWEEN: Pos = [1, 64, 0];

fn set(world: &mut Flat, rule: GameRule, value: RuleValue) {
    world.rules.set(rule, value).unwrap();
}

/// The block that a fluid tick leaves between two sources of `fluid`.
fn flow_between_sources(rules: &Rules, fluid: &str, conversion: (GameRule, bool)) -> u32 {
    let flowing = format!("{fluid}[level=1]");
    let mut world = rules.world(&[
        ([0, 64, 0], fluid),
        ([2, 64, 0], fluid),
        (BETWEEN, &flowing),
    ]);
    set(&mut world, conversion.0, RuleValue::Bool(conversion.1));
    let state = world.set[&BETWEEN];
    let mut random = TickRandom::new(&[1]);
    let reaction = rules.blocks.fluid_tick(&world, BETWEEN, state, &mut random);
    let new = reaction.blocks.iter().find(|(p, _)| *p == BETWEEN);
    new.map_or(state, |(_, s)| *s)
}

#[test]
fn the_conversion_rules_decide_whether_a_flow_becomes_a_source() {
    let rules = Rules::load();
    for (fluid, rule) in [
        ("water", WATER_SOURCE_CONVERSION),
        ("lava", LAVA_SOURCE_CONVERSION),
    ] {
        let on = flow_between_sources(&rules, fluid, (rule.rule(), true));
        assert_eq!(on, rules.state(fluid), "{fluid}");
        let off = flow_between_sources(&rules, fluid, (rule.rule(), false));
        assert_ne!(off, rules.state(fluid), "{fluid}");
    }
}

/// Whether any of many random ticks of the block at `at` changes something.
fn changes(
    rules: &Rules,
    world: &Flat,
    at: Pos,
    tick: impl Fn(&Rules, &Flat, u32, u64) -> Reaction,
) -> bool {
    let state = world.set[&at];
    (0..4000).any(|seed| {
        let reaction = tick(rules, world, state, seed);
        !reaction.blocks.is_empty() || !reaction.changes.is_empty()
    })
}

#[test]
fn vines_stop_spreading_without_spread_vines() {
    let rules = Rules::load();
    let at = [0, 68, 0];
    let mut world = rules.world(&[(at, "vine[north=true]"), ([0, 68, -1], "stone")]);
    let tick = |r: &Rules, w: &Flat, state, seed| {
        r.blocks
            .random_tick(w, at, state, &mut TickRandom::new(&[seed]))
    };
    assert!(changes(&rules, &world, at, tick));
    set(&mut world, SPREAD_VINES.rule(), RuleValue::Bool(false));
    assert!(!changes(&rules, &world, at, tick));
}

#[test]
fn a_fire_spread_radius_of_zero_stops_fire_and_lava() {
    let rules = Rules::load();
    let at = [0, 64, 0];
    let mut fire = rules.world(&[(at, "fire"), ([1, 64, 0], "white_wool")]);
    let burn = |r: &Rules, w: &Flat, state, seed| {
        r.blocks
            .scheduled_tick(w, at, state, &mut TickRandom::new(&[seed]))
    };
    let mut lava = rules.world(&[(at, "lava"), ([1, 65, 0], "oak_planks")]);
    let light = |r: &Rules, w: &Flat, state, seed| {
        r.blocks
            .random_tick(w, at, state, &mut TickRandom::new(&[seed]))
    };
    assert!(changes(&rules, &fire, at, burn));
    assert!(changes(&rules, &lava, at, light));
    for world in [&mut fire, &mut lava] {
        set(
            world,
            FIRE_SPREAD_RADIUS_AROUND_PLAYER.rule(),
            RuleValue::Int(0),
        );
    }
    assert!(!changes(&rules, &fire, at, burn));
    assert!(!changes(&rules, &lava, at, light));
}
