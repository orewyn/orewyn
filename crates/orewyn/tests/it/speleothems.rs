//! Dripstone that fills a cauldron, and the gas of potent sulfur.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Effected, TestClient};

use crate::common::building::{assert_blocks, joined, start, state_of, world};
use crate::common::worlds::{seen, until};

/// The ID of nausea in vanilla's registry.
const NAUSEA: i32 = 8;

fn place(instance: &Instance, blocks: &[([i32; 3], &str)]) {
    for ([x, y, z], block) in blocks {
        instance.command(&format!("setblock {x} {y} {z} {block}"));
    }
}

/// Glass around the sides of the cell at `pos`, which holds the fluid that is set in it.
fn walls(instance: &Instance, [x, y, z]: [i32; 3]) {
    let around = [[x - 1, y, z], [x + 1, y, z], [x, y, z - 1], [x, y, z + 1]];
    place(instance, &around.map(|at| (at, "glass")));
}

async fn ann(instance: &Instance) -> TestClient {
    let mut ann = joined(instance, "Ann").await;
    seen(&mut ann, 300).await;
    ann
}

#[tokio::test]
async fn a_stalactite_under_water_fills_a_cauldron() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    walls(&instance, [3, 68, 0]);
    place(
        &instance,
        &[
            ([3, 67, 0], "dripstone_block"),
            ([3, 68, 0], "water"),
            (
                [3, 66, 0],
                "pointed_dripstone[vertical_direction=down,thickness=tip]",
            ),
            ([3, 63, 0], "cauldron"),
        ],
    );
    // A random tick of the stalactite in most ticks.
    instance.command("gamerule random_tick_speed 4096");
    seen(&mut ann, 15_000).await;
    assert_blocks(&ann, &[([3, 63, 0], state_of("water_cauldron[level=3]"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn potent_sulfur_under_water_sickens_who_stands_at_its_vent() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann(&instance).await;
    walls(&instance, [0, 63, 0]);
    place(
        &instance,
        &[([0, 62, 0], "potent_sulfur"), ([0, 63, 0], "water")],
    );
    instance.command("tp Ann 0.5 63 0.5");
    let sick = |e: &Effected| matches!(e, Effected::Started { effect: NAUSEA, .. });
    let read = async |c: &mut TestClient, time| c.effected_for(time).await;
    let got = until(&mut ann, read, |got| got.iter().any(sick)).await;
    assert!(got.iter().any(sick), "{got:?}");
    instance.shutdown().await;
}
