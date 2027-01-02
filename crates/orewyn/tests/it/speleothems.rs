//! Dripstone that fills a cauldron, and the gas of potent sulfur.

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Effected, TestClient};

use crate::common::building::{joined, start, world};
use crate::common::worlds::until;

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

#[tokio::test]
async fn potent_sulfur_under_water_sickens_who_stands_at_its_vent() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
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
