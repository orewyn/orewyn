//! What the game rules change in the behaviour of blocks and fluids.

use orewyn_shared::world::behaviour::{BlockBehaviour, Pos};
use orewyn_shared::world::game_rules::{
    GameRule, LAVA_SOURCE_CONVERSION, RuleValue, WATER_SOURCE_CONVERSION,
};
use orewyn_shared::world::ticks::TickRandom;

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
