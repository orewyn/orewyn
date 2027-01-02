//! What breaks or turns to dirt a tick after what held it went, and that nothing else of a
//! plant or of soil changes by itself.

use orewyn_shared::world::behaviour::{BlockBehaviour, Pos};
use orewyn_shared::world::ticks::{Reaction, TickRandom};

use crate::vanilla::blocks::world::{Flat, Rules};

const AT: Pos = [0, 68, 0];
const BELOW: Pos = [0, 67, 0];
const ABOVE: Pos = [0, 69, 0];

/// What the block at [`AT`] does in the tick that it asks for, which it must ask for.
fn due(rules: &Rules, world: &Flat) -> Reaction {
    let state = world.set[&AT];
    let asked = rules.blocks.tick_after_update(world, AT, state);
    assert_eq!(asked.map(|(delay, _)| delay), Some(1), "{state}");
    rules
        .blocks
        .scheduled_tick(world, AT, state, &mut TickRandom::new(&[0]))
}

#[test]
fn a_plant_that_lost_what_held_it_breaks_a_tick_later() {
    let rules = Rules::load();
    for plant in [
        "sugar_cane",
        "cactus",
        "bamboo",
        "kelp_plant",
        "twisting_vines",
    ] {
        let world = rules.world(&[(BELOW, "air"), (AT, plant)]);
        let left = due(&rules, &world);
        let water = plant.starts_with("kelp");
        let gone = rules.state(if water { "water" } else { "air" });
        assert_eq!(left.blocks, [(AT, gone)], "{plant}");
    }
}

#[test]
fn farmland_and_a_path_under_a_solid_block_turn_to_dirt_a_tick_later() {
    let rules = Rules::load();
    let dirt = rules.state("dirt");
    for soil in ["farmland", "dirt_path"] {
        let world = rules.world(&[(AT, soil), (ABOVE, "stone")]);
        let left = due(&rules, &world);
        assert_eq!(left.changes[0].blocks, [(AT, dirt)], "{soil}");
    }
    let gated = rules.world(&[(AT, "dirt_path"), (ABOVE, "oak_fence_gate")]);
    let path = rules.state("dirt_path");
    assert_eq!(rules.blocks.tick_after_update(&gated, AT, path), None);
}

#[test]
fn random_ticks_leave_plants_soil_ice_and_copper_alone() {
    let rules = Rules::load();
    for block in [
        "wheat",
        "sugar_cane",
        "cactus",
        "farmland",
        "grass_block",
        "oak_leaves",
        "ice",
        "copper_block",
        "budding_amethyst",
        "pointed_dripstone",
        "closed_eyeblossom",
    ] {
        let state = rules.state(block);
        assert!(!rules.blocks.ticks_randomly(state), "{block}");
    }
}
