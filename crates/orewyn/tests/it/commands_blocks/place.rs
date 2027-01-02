//! `place`: what the console is told, and the structure that a client sees. What `template`,
//! `jigsaw` and `feature` place is held to vanilla by the block cases.

use crate::common;

use crate::common::scene::start;
use common::building::{joined, world};
use common::mobs::spawned;
use common::rcon;
use common::worlds::watch;
use orewyn::tools::testclient::Other;

#[tokio::test]
async fn place_answers_as_vanilla_and_refuses_what_it_cannot_do() {
    let extra = rcon::CONFIG.to_owned() + &world("creative", 0.5, None);
    let instance = start(&extra, "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut console = rcon::logged_in(&instance).await;
    for (line, answer) in [
        (
            "place template minecraft:igloo/top 4 63 4",
            "Loaded template \"minecraft:igloo/top\" at 4, 63, 4",
        ),
        (
            "place feature end_platform 0 64 0",
            "Placed \"minecraft:end_platform\" at 0, 64, 0",
        ),
        (
            "place template acme:nothing 0 63 0",
            "There is no template with ID \"acme:nothing\"",
        ),
        (
            "place feature acme:nothing 0 63 0",
            "There is no feature with type \"acme:nothing\"",
        ),
        (
            "place jigsaw acme:nothing acme:nothing 1 0 63 0",
            "Failed to generate jigsaw",
        ),
        (
            "place structure igloo 0 63 0",
            "The generator of this world has no structures",
        ),
        (
            "place template minecraft:igloo/top 16 63 4 none none 1 1 strict",
            "Loaded template \"minecraft:igloo/top\" at 16, 63, 4",
        ),
        (
            "place template minecraft:igloo/top 4000 63 0",
            "That position is not loaded",
        ),
        ("place feature oak 4000 63 0", "That position is not loaded"),
    ] {
        assert_eq!(console.run(line).await, answer, "{line}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn each_placed_jigsaw_brings_its_own_mobs() {
    // With this seed the first pick is a child, who stands outside its template's box.
    let seed = "seed = \"1663341875487337577\"\n";
    let extra = rcon::CONFIG.to_owned() + &world("creative", 0.5, None) + seed;
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut console = rcon::logged_in(&instance).await;
    let line = "place jigsaw minecraft:village/plains/villagers minecraft:bottom 1 4 65 4";
    for _ in 0..2 {
        assert_eq!(console.run(line).await, "Generated jigsaw at 4, 65, 4");
        let came = |got: &[Other]| spawned(got, "villager") > 0;
        let others = watch(&instance, &mut ann, came).await;
        assert_eq!(spawned(&others, "villager"), 1);
    }
    instance.shutdown().await;
}
