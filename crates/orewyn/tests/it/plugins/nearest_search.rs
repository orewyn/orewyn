//! `locate-biome` and `locate-point` of `host:blocks/read`: a plugin finds what `/locate`
//! finds, also a bell in a chunk that is not loaded.

use crate::common::scene;
use std::path::Path;

use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use common::building::joined;
use common::lists::run;
use common::plugins;
use common::worlds::{message, seen};

/// A saved overworld that the searchable test generator makes, and a flat Nether.
fn worlds(save: &Path, default: &str) -> String {
    let table = |id: &str, kind: &str, generator: &str| {
        format!(
            "[worlds.\"{id}\"]\ntype = \"minecraft:{kind}\"\ngame-mode = \"creative\"\n\
             generator = \"{generator}\"\nspawn = [0.5, 63.0, 0.5]\nstorage = \"vanilla:anvil\"\n\
             path = {:?}\n",
            save.join(kind).display()
        )
    };
    format!(
        "[worlds]\nview-distance = 2\ndefault = \"{default}\"\n{}{}",
        table("orewyn:world", "overworld", "test:landmarks"),
        table("orewyn:nether", "the_nether", "test:flat"),
    )
}

async fn expect(client: &mut TestClient, line: &str, say: &str) {
    let want = message(say);
    let mut got: Vec<Seen> = run(client, line).await;
    for _ in 0..100 {
        if got.contains(&want) {
            return;
        }
        got.extend(seen(client, 100).await);
    }
    panic!("no `{say}` after `{line}`: {got:?}");
}

#[tokio::test]
async fn a_plugin_finds_the_locate_biome_and_bell() {
    let save = tempfile::tempdir().unwrap();
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_portals",
        "orewyn_test_landmarks",
    ]));
    let config = plugins::config(&dir, &worlds(save.path(), "orewyn:world"));
    let instance = common::portals::start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    scene::block(&instance, [4, 64, 3], "bell");
    seen(&mut ann, 1000).await;

    let bell = "minecraft:meeting at 4 64 3";
    expect(&mut ann, "point orewyn:world minecraft:meeting", bell).await;
    expect(
        &mut ann,
        "point orewyn:world minecraft:home",
        "nothing near",
    )
    .await;
    expect(
        &mut ann,
        "biome orewyn:world minecraft:plains",
        "minecraft:plains at 32 63 48",
    )
    .await;
    expect(
        &mut ann,
        "biome orewyn:world minecraft:desert",
        "nothing near",
    )
    .await;
    expect(
        &mut ann,
        "point orewyn:world minecraft:nowhere",
        "no point of interest `minecraft:nowhere`",
    )
    .await;
    instance.shutdown().await;

    // Nobody is in the overworld now, so the search reads it from disk.
    let config = plugins::config(&dir, &worlds(save.path(), "orewyn:nether"));
    let instance = common::portals::start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    expect(&mut ann, "point orewyn:world minecraft:meeting", bell).await;
    instance.shutdown().await;
}
