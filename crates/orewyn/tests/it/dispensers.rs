//! Droppers and dispensers in a running instance: a second player hears them.

use crate::common;

use common::building::{joined, start, world};
use common::worlds::seen;
use orewyn::tools::testclient::Seen;

const DISPENSER: (i32, i32, i32) = (2, 63, 0);

/// The level events at the dispenser, in the order that they arrived.
fn events(seen: &[Seen]) -> Vec<(i32, i32)> {
    seen.iter()
        .filter_map(|s| match s {
            Seen::LevelEvent(event, DISPENSER, data, _) => Some((*event, *data)),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_second_player_hears_a_dispense_and_an_empty_one() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    instance.command("setblock 2 63 0 dispenser[facing=up]");
    instance.command("setblock 3 63 0 redstone_block");
    // Empty: the click of an empty one, and nothing else.
    assert_eq!(events(&seen(&mut bob, 1_000).await), [(1001, 0)]);

    instance.command("setblock 3 63 0 air");
    instance.command("setblock 2 63 0 air");
    instance.command(
        "setblock 2 63 0 dropper[facing=up]{Items:[{Slot:0b,id:\"minecraft:dirt\",count:1}]}",
    );
    seen(&mut bob, 500).await;
    instance.command("setblock 3 63 0 redstone_block");
    // The click and the smoke upwards.
    assert_eq!(events(&seen(&mut bob, 1_000).await), [(1000, 0), (2000, 1)]);
    instance.shutdown().await;
}
