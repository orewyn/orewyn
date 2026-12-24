//! Crops, stems, ageing blocks and what a tick may give.

use orewyn_shared::world::behaviour::BlockBehaviour;

use super::{AT, Flat, RULES, only, state};

/// One block, what it stands on, and the one thing a random tick can turn it into.
#[test]
fn a_tick_gives_only_the_next_age() {
    for (ground, from, to) in [
        ("farmland", "wheat[age=0]", "wheat[age=1]"),
        ("farmland", "carrots[age=6]", "carrots[age=7]"),
        ("farmland", "beetroots[age=2]", "beetroots[age=3]"),
        ("farmland", "torchflower_crop[age=1]", "torchflower"),
        ("soul_sand", "nether_wart[age=0]", "nether_wart[age=1]"),
        (
            "grass_block",
            "sweet_berry_bush[age=1]",
            "sweet_berry_bush[age=2]",
        ),
        ("sand", "cactus[age=3]", "cactus[age=4]"),
        ("stone", "copper_block", "exposed_copper"),
        ("stone", "exposed_cut_copper", "weathered_cut_copper"),
        (
            "stone",
            "cut_copper_stairs[facing=east,half=top]",
            "exposed_cut_copper_stairs[facing=east,half=top]",
        ),
    ] {
        let world = Flat::new(ground, &[(AT, from)]);
        assert_eq!(world.outcomes(AT, AT), only(&[to]), "{from}");
    }
}

#[test]
fn full_grown_and_waxed_blocks_do_not_tick() {
    for block in [
        "wheat[age=7]",
        "beetroots[age=3]",
        "nether_wart[age=3]",
        "oxidized_copper",
        "waxed_copper_block",
        "oak_leaves[persistent=true]",
        "kelp[age=25]",
    ] {
        assert!(!RULES.blocks.ticks_randomly(state(block)), "{block}");
    }
}

#[test]
fn crops_need_light() {
    let mut dark = Flat::new("farmland", &[(AT, "wheat[age=0]")]);
    dark.sky = 8;
    assert!(dark.outcomes(AT, AT).is_empty());
}

#[test]
fn a_wheat_crop_matures() {
    let mut world = Flat::new("farmland[moisture=7]", &[(AT, "wheat")]);
    assert!(world.grow(AT, 500, |w| w.is(AT, "wheat[age=7]")));
}

#[test]
fn a_stem_grows_up_and_puts_its_fruit_beside_it() {
    let mut world = Flat::new("farmland", &[(AT, "pumpkin_stem[age=7]")]);
    world.ground = state("dirt");
    assert!(world.grow(AT, 500, |w| w.name(AT) == "minecraft:attached_pumpkin_stem"));
    let fruit = world.set.values().filter(|s| **s == state("pumpkin"));
    assert_eq!(fruit.count(), 1);
}
