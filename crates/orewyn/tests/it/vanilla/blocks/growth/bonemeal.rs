//! Bone meal: what one use changes, and when it is kept.

use std::collections::BTreeSet;

use orewyn_shared::world::behaviour::{BlockBehaviour, BlockView, Held, ItemUse, Pos, Side, Used};
use orewyn_shared::world::ticks::TickRandom;

use super::{AT, Flat, RULES, state};

/// Every block that a use of bone meal on `AT` can set, over many uses; and whether one use
/// costs the item.
pub fn used(world: &Flat) -> (bool, Vec<(Pos, u32)>) {
    let used = ItemUse {
        item: "minecraft:bone_meal",
        clicked: Some((AT, Side::Up, [0.5, 1.0, 0.5])),
        eyes: [8.5, 66.6, 8.5],
        yaw: 0.0,
        pitch: 90.0,
        reach: 5.0,
        shielded: false,
    };
    let mut taken = false;
    let mut blocks = Vec::new();
    for seed in 0..200 {
        let mut random = TickRandom::new(&[seed]);
        match RULES.blocks.use_item(world, &used, &mut random) {
            Used::Done { reaction, held } => {
                assert_eq!(held, Held::UseOne);
                taken = true;
                blocks.extend(reaction.changes.into_iter().flat_map(|c| c.blocks));
            }
            Used::NotMine => {}
            Used::Refused => panic!("bone meal is never refused"),
        }
    }
    (taken, blocks)
}

pub fn at(blocks: &[(Pos, u32)], pos: Pos) -> BTreeSet<u32> {
    blocks.iter().filter(|b| b.0 == pos).map(|b| b.1).collect()
}

#[test]
fn a_crop_grows_two_to_five_stages() {
    let (taken, blocks) = used(&Flat::new("farmland", &[(AT, "wheat[age=1]")]));
    assert!(taken);
    let want = (3..=6).map(|age| state(&format!("wheat[age={age}]")));
    assert_eq!(at(&blocks, AT), want.collect());
}

#[test]
fn bone_meal_is_kept_where_nothing_can_grow() {
    for (ground, block) in [
        ("farmland", "wheat[age=7]"),
        ("stone", "stone"),
        ("stone", "copper_block"),
        ("farmland", "pumpkin_stem[age=7]"),
    ] {
        let (taken, blocks) = used(&Flat::new(ground, &[(AT, block)]));
        assert!(!taken && blocks.is_empty(), "{block}");
    }
}

#[test]
fn a_sapling_takes_bone_meal_and_becomes_a_tree() {
    let world = Flat::new("grass_block", &[(AT, "oak_sapling[stage=1]")]);
    let (taken, blocks) = used(&world);
    assert!(taken);
    let log = state("oak_log");
    assert!(blocks.iter().any(|b| b.1 == log));
}

#[test]
fn grass_gets_tufts_and_short_grass_grows_tall() {
    let ground = [AT[0], AT[1] - 1, AT[2]];
    let (taken, blocks) = used(&Flat::new("stone", &[(AT, "short_grass")]));
    assert!(taken);
    let above = [AT[0], AT[1] + 1, AT[2]];
    assert_eq!(at(&blocks, above), only_one("tall_grass[half=upper]"));
    let meadow: Vec<(Pos, &str)> = (-3..=3)
        .flat_map(|x| (-3..=3).map(move |z| ([AT[0] + x, ground[1], AT[2] + z], "grass_block")))
        .chain([(AT, "grass_block")])
        .collect();
    let (taken, blocks) = used(&Flat::new("stone", &meadow));
    assert!(taken);
    let tuft = state("short_grass");
    assert!(blocks.iter().any(|b| b.1 == tuft));
}

fn only_one(block: &str) -> BTreeSet<u32> {
    BTreeSet::from([state(block)])
}

#[test]
fn a_vine_grows_from_its_head_when_the_plant_below_it_is_used() {
    let above = [AT[0], AT[1] + 1, AT[2]];
    let next = [AT[0], AT[1] + 2, AT[2]];
    let world = Flat::new(
        "stone",
        &[
            (AT, "twisting_vines_plant"),
            (above, "twisting_vines[age=3]"),
        ],
    );
    let (_, blocks) = used(&world);
    assert!(at(&blocks, next).contains(&state("twisting_vines[age=4]")));
    assert_eq!(world.state(next), Some(state("air")));
}
