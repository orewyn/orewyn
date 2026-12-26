//! `place`: what the console is told, and the structure that a client sees. What `template`,
//! `jigsaw` and `feature` place is held to vanilla by the block cases.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{joined, registry_id, start, state, world};
use common::lists::Lists;
use common::rcon::Rcon;
use common::worlds::{join, seen};
use orewyn::tools::testclient::{Other, TestClient};
use std::time::Duration;

const PASSWORD: &str = "eight888";

async fn console(instance: &orewyn::instance::Instance) -> Rcon {
    let mut console = Rcon::connect(instance.rcon_addr().unwrap()).await;
    assert!(console.login(PASSWORD).await.unwrap());
    console
}

fn rcon() -> String {
    format!("[rcon]\nenabled = true\nport = 0\npassword = \"{PASSWORD}\"\n")
}

#[tokio::test]
async fn place_answers_as_vanilla_and_refuses_what_it_cannot_do() {
    let extra = rcon() + &world("creative", 0.5, None);
    let instance = start(&extra, "stone").await;
    let _ann = joined(&instance, "Ann").await;
    let mut console = console(&instance).await;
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

/// How many entities of the type `kind` the client is told of from now.
async fn spawned(client: &mut TestClient, kind: &str) -> usize {
    let kind = registry_id("entity_type", kind);
    let others = client.others_for(Duration::from_secs(2)).await.unwrap();
    others
        .iter()
        .filter(|o| matches!(o, Other::Spawned { kind: k, .. } if *k == kind))
        .count()
}

#[tokio::test]
async fn each_placed_jigsaw_brings_its_own_mobs() {
    // With this seed the first pick is a child, who stands outside its template's box.
    let seed = "seed = \"1663341875487337577\"\n";
    let extra = rcon() + &world("creative", 0.5, None) + seed;
    let instance = start(&extra, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut console = console(&instance).await;
    let line = "place jigsaw minecraft:village/plains/villagers minecraft:bottom 1 4 65 4";
    for _ in 0..2 {
        assert_eq!(console.run(line).await, "Generated jigsaw at 4, 65, 4");
        assert_eq!(spawned(&mut ann, "villager").await, 1);
    }
    instance.shutdown().await;
}

/// The cauldrons in the box that the hut can be in.
fn cauldrons(client: &TestClient) -> usize {
    let cauldron = state("cauldron");
    let columns = (0..16).flat_map(|x| (0..16).map(move |z| (x, z)));
    columns
        .map(|(x, z)| {
            (0..200)
                .filter(|&y| client.block_at(x, y, z) == cauldron)
                .count()
        })
        .sum()
}

#[tokio::test]
async fn a_placed_structure_is_seen_whatever_its_biome() {
    let ops = Lists::new("place-structure");
    let extra = ops.toml()
        + &rcon()
        + "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\nseed = \"1\"\n\
           game-mode = \"creative\"\ngenerator = \"orewyn:flat\"\n\
           spawn = [8.5, 120.0, 8.5]\n";
    let instance = start(&extra, "stone").await;
    // Vanilla terrain takes a debug build longer than `joined` waits, on a busy machine.
    let (mut ann, _) = join(&instance, "Ann").await;
    let loaded = ann.wait_for_chunks(25, Duration::from_mins(3)).await;
    assert!(loaded.unwrap(), "no chunks");
    seen(&mut ann, 1000).await;
    assert_eq!(cauldrons(&ann), 0);
    let answer = console(&instance)
        .await
        .run("place structure swamp_hut 8 120 8")
        .await;
    assert_eq!(
        answer,
        "Generated structure \"minecraft:swamp_hut\" at 8, 120, 8"
    );
    seen(&mut ann, 1000).await;
    assert_eq!(cauldrons(&ann), 1);
    // Where the seed gives the igloo a basement, whose template holds the villager.
    assert_eq!(
        console(&instance)
            .await
            .run("place structure igloo -8 120 24")
            .await,
        "Generated structure \"minecraft:igloo\" at -8, 120, 24"
    );
    assert_eq!(spawned(&mut ann, "villager").await, 1);
    instance.shutdown().await;
}
