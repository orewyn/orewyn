//! What a plugin needs to run portal travel itself: a portal that leads nowhere is raised
//! with no target, `find-points` finds portals in chunks that are not loaded, and the `use`
//! hook says which hand used a block.

use std::path::Path;

use orewyn::config::Config;
use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};

use crate::common;
use common::building::{item, joined, state};
use common::lists::run;
use common::plugins;
use common::portals::{becomes, build_frame, click, light, start};
use common::worlds::{message, nothing_for, seen, seen_until};

/// An overworld and a Nether in different folders, so that no portal links them.
fn unlinked(save: &Path, default: &str) -> String {
    let table = |id: &str, kind: &str| {
        format!(
            "[worlds.\"{id}\"]\ntype = \"minecraft:{kind}\"\ngame-mode = \"creative\"\n\
             generator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\nstorage = \"vanilla:anvil\"\n\
             path = {:?}\n",
            save.join(kind).display()
        )
    };
    format!(
        "[worlds]\nview-distance = 2\ndefault = \"{default}\"\n{}{}",
        table("orewyn:world", "overworld"),
        table("orewyn:nether", "the_nether"),
    )
}

fn config(dir: &plugins::Dir, save: &Path, default: &str) -> Config {
    plugins::config(dir, &unlinked(save, default))
}

async fn expect(
    client: &mut orewyn::tools::testclient::TestClient,
    got: &mut Vec<Seen>,
    say: &str,
) {
    let want = message(say);
    for _ in 0..100 {
        if got.contains(&want) {
            return;
        }
        got.extend(seen(client, 100).await);
    }
    panic!("no `{say}`: {got:?}");
}

#[tokio::test]
async fn a_plugin_hears_of_a_portal_to_nowhere_and_finds_it_again_unloaded() {
    let save = tempfile::tempdir().unwrap();
    let dir = plugins::package_of("orewyn_test_portals");
    let instance = start(&config(&dir, save.path(), "orewyn:world")).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;
    ann.move_to(2.0, 64.0, 3.5).await.unwrap();
    expect(&mut ann, &mut Vec::new(), "this portal leads nowhere").await;
    instance.shutdown().await;

    // Nobody is in the overworld now, so the search reads it from disk.
    let instance = start(&config(&dir, save.path(), "orewyn:nether")).await;
    let mut ann = joined(&instance, "Ann").await;
    let mut got = run(&mut ann, "find orewyn:world").await;
    expect(&mut ann, &mut got, "found 6").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_that_a_plugin_moves_into_a_portal_does_not_travel_at_once() {
    let save = tempfile::tempdir().unwrap();
    let dir = plugins::package_of("orewyn_test_portals");
    let instance = start(&config(&dir, save.path(), "orewyn:world")).await;
    let mut ann = joined(&instance, "Ann").await;
    build_frame(&mut ann).await;
    light(&mut ann).await;
    ann.command("into").await.unwrap();
    let moved = |s: &Seen| matches!(s, Seen::Teleport { .. });
    let got = seen_until(&mut ann, |_, got| got.iter().any(moved)).await;
    let nowhere = message("this portal leads nowhere");
    assert!(!got.contains(&nowhere), "{got:?}");
    nothing_for(&mut ann, 1500, |s| *s == nowhere).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_use_hook_says_which_hand_used_the_block() {
    let save = tempfile::tempdir().unwrap();
    let dir = plugins::package_of("orewyn_test_portals");
    let instance = start(&config(&dir, save.path(), "orewyn:world")).await;
    let mut ann = joined(&instance, "Ann").await;
    click(&mut ann, "crafting_table", [0, 62, 3], BlockFace::Up).await;
    becomes(&mut ann, [0, 63, 3], state("crafting_table")).await;
    ann.use_item_on([0, 63, 3], BlockFace::Up, 2).await.unwrap();
    expect(&mut ann, &mut Vec::new(), "used with the main hand").await;
    // The off hand's slot in the inventory window.
    ann.set_creative_slot(45, item("stick")).await.unwrap();
    ann.use_hand_on(InteractionHand::OffHand, [0, 63, 3], BlockFace::Up, 1.0, 3)
        .await
        .unwrap();
    expect(&mut ann, &mut Vec::new(), "used with the off hand").await;
    instance.shutdown().await;
}
