//! The first tick of a flame, and lighting and putting out by hand, against the rules of
//! vanilla 26.4.1.

use crate::vanilla::blocks::world::{Flat, Rules};
use orewyn_shared::world::behaviour::{
    BlockBehaviour, BlockUse, Held, ItemFacts, ItemUse, Pos, Side, Used,
};
use orewyn_shared::world::ticks::TickRandom;

const AT: Pos = [0, 64, 0];
const EAST: Pos = [1, 64, 0];

#[test]
fn a_new_flame_asks_for_its_first_tick_in_30_to_39() {
    let rules = Rules::load();
    let world = rules.world(&[(AT, "fire")]);
    let (delay, _) = rules
        .blocks
        .tick_after_update(&world, AT, rules.state("fire"))
        .unwrap();
    assert!((30..=39).contains(&delay));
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
