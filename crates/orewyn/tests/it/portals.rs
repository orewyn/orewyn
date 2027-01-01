//! Nether portals: a portal stands only in a whole frame, and plugins hear of the world that
//! it leads to.

use orewyn::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};

use crate::common;
use common::building::{joined, state};
use common::clients::only;
use common::plugins;
use common::portals::{INSIDE, becomes, build_frame, light, save, start, worlds};
use common::worlds::{message, seen_until};

#[tokio::test]
async fn a_broken_frame_puts_the_portal_out() {
    let dir = tempfile::tempdir().unwrap();
    let config = save(&dir.path().join("world"), "creative");
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;
    ann.dig(
        PlayerActionKind::StartDestroyBlock,
        [0, 65, 3],
        BlockFace::Up,
        2,
    )
    .await
    .unwrap();
    for at in INSIDE {
        becomes(&mut ann, at, state("air")).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn worlds_that_name_each_other_are_linked_across_folders() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("world");
    let hell = dir.path().join("hell");
    let shared = worlds(&path, "creative");
    let table = "[worlds.\"orewyn:nether\"]";
    let (before, nether) = shared.split_once(table).unwrap();
    let nether = nether.replacen(&format!("{path:?}"), &format!("{hell:?}"), 1);
    let named = before.replacen(
        "[worlds.\"orewyn:world\"]",
        "[worlds.\"orewyn:world\"]\nnether = \"orewyn:nether\"",
        1,
    );
    let plugin = only("test:portal-watch");
    let config = plugins::config(&plugin, &format!("{named}{table}{nether}"));
    let instance = start(&config).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;
    ann.move_to(2.0, 64.0, 3.5).await.unwrap();
    let told = message("Nether portal would lead to orewyn:nether");
    seen_until(&mut ann, |_, got| got.contains(&told)).await;
    instance.shutdown().await;
}
