//! Spread, decay, melting and the ground.

use orewyn_shared::world::ticks::{Reaction, TickRandom};

use orewyn_shared::world::behaviour::BlockBehaviour;

use super::{AT, Flat, RULES, only, state};

#[test]
fn grass_spreads_onto_dirt_and_dies_under_stone() {
    let beside = [AT[0] + 1, AT[1] - 1, AT[2]];
    let ground = [AT[0], AT[1] - 1, AT[2]];
    let mut world = Flat::new("dirt", &[(ground, "grass_block")]);
    assert!(world.grow(ground, 100, |w| w.name(beside) == "minecraft:grass_block"));
    world.apply(Reaction {
        blocks: vec![(AT, state("stone"))],
        ..Reaction::default()
    });
    assert_eq!(world.outcomes(ground, ground), only(&["dirt"]));
}

#[test]
fn leaves_far_from_a_log_decay() {
    let leaves = "oak_leaves[distance=7,persistent=false]";
    let world = Flat::new("stone", &[(AT, leaves)]);
    assert_eq!(world.outcomes(AT, AT), only(&["air"]));
    let log = [AT[0] + 1, AT[1], AT[2]];
    let near = Flat::new("stone", &[(AT, leaves), (log, "oak_log")]);
    let mut random = TickRandom::new(&[0]);
    let tick = RULES
        .blocks
        .scheduled_tick(&near, AT, state(leaves), &mut random);
    let want = state("oak_leaves[distance=1,persistent=false]");
    assert_eq!(tick.blocks, [(AT, want)]);
}

#[test]
fn ice_and_snow_melt_near_light() {
    for (block, into, melts_at) in [("ice", "water", 11), ("snow", "air", 12)] {
        let mut world = Flat::new("stone", &[(AT, block)]);
        world.block = melts_at - 1;
        assert!(world.outcomes(AT, AT).is_empty(), "{block}");
        world.block = melts_at;
        assert_eq!(world.outcomes(AT, AT), only(&[into]), "{block}");
    }
}

#[test]
fn farmland_dries_and_wets() {
    let ground = [AT[0], AT[1] - 1, AT[2]];
    let water = [AT[0] + 4, AT[1] - 1, AT[2]];
    let dry = Flat::new("stone", &[(ground, "farmland[moisture=3]")]);
    assert_eq!(
        dry.outcomes(ground, ground),
        only(&["farmland[moisture=2]"])
    );
    let wet = Flat::new("stone", &[(ground, "farmland"), (water, "water")]);
    assert_eq!(
        wet.outcomes(ground, ground),
        only(&["farmland[moisture=7]"])
    );
    let bare = Flat::new("stone", &[(ground, "farmland")]);
    assert_eq!(bare.outcomes(ground, ground), only(&["dirt"]));
}

#[test]
fn amethyst_buds_on_budding_amethyst() {
    let above = [AT[0], AT[1] + 1, AT[2]];
    let world = Flat::new("stone", &[(AT, "budding_amethyst")]);
    assert_eq!(
        world.outcomes(AT, above),
        only(&["small_amethyst_bud[facing=up]"])
    );
}
