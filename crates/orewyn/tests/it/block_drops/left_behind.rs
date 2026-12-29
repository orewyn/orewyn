//! What a block that a player breaks leaves in its place (issue #2896).

use crate::common;

use common::building::{item, seen_until_ack, state_of};
use common::worlds::seen;
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;
use orewyn::tools::testclient::{Seen, TestClient};

use super::{AT, dropped, with};

const SILK: &str = r#"netherite_pickaxe[enchantments={"minecraft:silk_touch":1}]"#;

/// Digs the block at [`AT`], which takes no time or a little by hand. `nth` counts the
/// digs of the client.
async fn mine(ann: &mut TestClient, nth: i32) -> Vec<Seen> {
    let (start, stop) = (2 * nth + 1, 2 * nth + 2);
    common::building::dig(ann, PlayerActionKind::StartDestroyBlock, AT, start).await;
    let mut got = seen(ann, 2_000).await;
    common::building::dig(ann, PlayerActionKind::StopDestroyBlock, AT, stop).await;
    got.extend(seen_until_ack(ann, stop).await);
    got
}

fn at(ann: &TestClient) -> Option<u32> {
    ann.block_at(AT[0], AT[1], AT[2])
}

#[tokio::test]
async fn broken_ice_leaves_water_where_vanilla_does() {
    let air = Some(0);
    let water = state_of("water");
    // The block, what lies under it and what is left.
    let by_hand: &[_] = &[
        ("ice", "stone", water),
        ("frosted_ice", "stone", water),
        ("ice", "water", water),
        ("ice", "air", air),
        ("packed_ice", "stone", air),
    ];
    let cases = [
        ("survival", None, by_hand),
        ("survival", Some(SILK), &[("ice", "stone", air)]),
        ("creative", None, &[("ice", "stone", air)]),
    ];
    for (mode, held, blocks) in cases {
        let (instance, mut ann) = with(mode, held).await;
        for (nth, &(block, below, want)) in (0..).zip(blocks) {
            instance.command("setblock 2 63 0 air");
            instance.command(&format!("setblock 2 62 0 {below}"));
            instance.command(&format!("setblock 2 63 0 {block}"));
            seen(&mut ann, 300).await;
            mine(&mut ann, nth).await;
            assert_eq!(at(&ann), want, "{block} {mode} {held:?} on {below}");
        }
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_dig_takes_one_turtle_egg_of_a_stack() {
    let two = state_of("turtle_egg[eggs=2]");
    let cases = [
        ("survival", None, 3, two, Vec::new()),
        ("survival", Some(SILK), 3, two, vec![item("turtle_egg")]),
        ("survival", None, 1, Some(0), Vec::new()),
        // Creative takes the whole stack.
        ("creative", None, 3, Some(0), Vec::new()),
    ];
    for (mode, held, eggs, want, drops) in cases {
        let (instance, mut ann) = with(mode, held).await;
        instance.command("gamerule random_tick_speed 0");
        instance.command(&format!("setblock 2 63 0 turtle_egg[eggs={eggs}]"));
        seen(&mut ann, 300).await;
        let got = mine(&mut ann, 0).await;
        assert_eq!(at(&ann), want, "{mode} {held:?} {eggs}");
        assert_eq!(dropped(&got), drops, "{mode} {held:?} {eggs}");
        let cracked = got.iter().any(|s| {
            matches!(s, Seen::PlayedSound { name, .. } if name == "minecraft:entity.turtle.egg_break")
        });
        assert_eq!(cracked, mode == "survival", "{got:?}");
        instance.shutdown().await;
    }
}
