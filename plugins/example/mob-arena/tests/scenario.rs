//! What a player sees of the baked world. Run with `cargo orewyn test`, which builds the
//! package first.

use orewyn_sdk_test::prelude::*;

#[test]
fn a_player_gets_the_arena() {
    Scenario::new()
        .plugin_under_test()
        .generator("example:mob-arena")
        .player("alice")
        .observe_block(9, "alice", 0, 63, 0)
        .observe_block(9, "alice", 10, 66, 10)
        .observe_block(9, "alice", 0, 72, 22)
        .observe_block(9, "alice", 40, 63, 0)
        .observe_block(9, "alice", 0, 65, -20)
        .steps(10)
        .assert(|view| {
            assert_eq!(
                view.blocks("alice"),
                [
                    "0,63,0 minecraft:chiseled_stone_bricks",
                    "0,65,-20 minecraft:iron_bars[east=true,north=false,south=false,waterlogged=false,west=true]",
                    "0,72,22 minecraft:dark_oak_planks",
                    "10,66,10 minecraft:soul_lantern[hanging=false,waterlogged=false]",
                    "40,63,0 minecraft:air",
                ]
            );
        });
}
