//! A crafting grid that no recipe takes: a client sees and takes what `test:stations` says
//! ([ADR-3623](../../../../../../docs/adr/ADR-3623-a-plugin-answers-a-crafting-grid-that-no-recipe-takes.md)).

use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::{Dir, open, place, put, start_in, stations};
use crate::common::building::joined;
use crate::common::inventory::{Player, some};
use crate::common::plugins::stage;
use crate::common::scene;
use orewyn::instance::Instance;

const ROD: &str = "stick[custom_name='Rod']";
const CHEAT: &str = "stick[custom_name='Cheat']";

async fn ann() -> (Dir, tempfile::TempDir, Instance, Player) {
    let dir = scene::add(stations());
    let save = tempfile::tempdir().unwrap();
    let instance = start_in(&dir, &save.path().join("world")).await;
    let ann = Player::new(joined(&instance, "Ann").await);
    (dir, save, instance, ann)
}

fn named(player: &Player, name: &str) -> bool {
    format!("{:?}", player.own.components).contains(name)
}

#[tokio::test]
async fn the_own_grid_makes_and_takes_what_a_plugin_says() {
    let (_dir, _save, instance, mut ann) = ann().await;
    place(&instance, &mut ann, "stone", &["paper 2", ROD]).await;
    // The paper and the stick, after the block in the hotbar, into two cells.
    for (from, to) in [(37, 1), (38, 2)] {
        ann.pick(from).await;
        ann.pick(to).await;
    }
    ann.until(|p| p.own.at(0) == some("emerald", 1) && named(p, "Rod"))
        .await;
    // Each take uses one paper, and the named stick stays in its cell.
    ann.click(0, 0, 0, ContainerInput::QuickMove).await;
    ann.synced().await;
    let stored: Vec<_> = (9..45).filter_map(|slot| ann.own.at(slot)).collect();
    assert_eq!(stored.first(), some("emerald", 2).as_ref(), "{:?}", ann.own);
    assert_eq!(
        [ann.own.at(0), ann.own.at(1), ann.own.at(2)],
        [None, None, some("stick", 1)]
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_crafting_table_makes_nothing_of_an_answer_that_would_add_items() {
    let (_dir, _save, instance, mut ann) = ann().await;
    open(&instance, &mut ann, "crafting_table", &["paper", CHEAT]).await;
    // The result, nine cells and 27 main slots before the hotbar.
    put(&mut ann, 37, 2).await;
    ann.synced().await;
    assert_eq!(ann.screen().at(0), None);
    assert_eq!(ann.screen().at(1), some("paper", 1));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_crafting_table_shows_and_gives_what_a_plugin_says() {
    let (_dir, _save, instance, mut ann) = ann().await;
    open(&instance, &mut ann, "crafting_table", &["paper", ROD]).await;
    put(&mut ann, 37, 2).await;
    ann.until_shows(&[(0, some("emerald", 1))]).await;
    let window = ann.window();
    ann.click(window, 0, 0, ContainerInput::Pickup).await;
    ann.until_shows(&[(0, None), (1, None), (2, some("stick", 1))])
        .await;
    ann.until(|p| p.screen().cursor == some("emerald", 1)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_crafter_shows_and_throws_what_a_plugin_says() {
    let (_dir, _save, instance, mut ann) = ann().await;
    // A crafter faces north as it is set, into the chest.
    scene::block(&instance, [2, 63, -1], "chest");
    let slots = "crafter{Items:[{Slot:0b,id:\"minecraft:paper\",count:1},\
         {Slot:1b,id:\"minecraft:stick\",count:1,\
         components:{\"minecraft:custom_name\":\"Rod\"}}]}";
    scene::block(&instance, [2, 63, 0], slots);
    let crafter = crate::common::building::state_of("crafter");
    ann.until(|p| p.client.block_at(2, 63, 0) == crafter).await;
    ann.use_on([2, 63, 0]).await;
    ann.until(|p| p.open.is_some() && p.screen().at(45) == some("emerald", 1))
        .await;
    scene::block(&instance, [3, 63, 0], "redstone_block");
    ann.until_shows(&[(0, None), (1, None), (45, None)]).await;
    // The result and what stays both leave the crafter.
    ann.close().await;
    ann.use_on([2, 63, -1]).await;
    ann.until_shows(&[(0, some("emerald", 1)), (1, some("stick", 1))])
        .await;
    instance.shutdown().await;
}

/// A plugin that names items and claims no block and no item is asked too.
#[tokio::test]
async fn a_plugin_that_claims_nothing_else_is_asked() {
    let manifest = "id = \"test:stations\"\nversion = \"1.0.0\"\ncrafting = [\"minecraft:paper\"]\n\
         [permissions]\nrequest = [\"host:log/write\", \"host:recipes/read\", \"host:recipes/write\"]\n";
    let dir = scene::add(stage(&[("orewyn_test_stations", &[manifest.to_owned()])]));
    let save = tempfile::tempdir().unwrap();
    let instance = start_in(&dir, &save.path().join("world")).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    open(&instance, &mut ann, "crafting_table", &["paper", ROD]).await;
    put(&mut ann, 37, 2).await;
    ann.until_shows(&[(0, some("emerald", 1))]).await;
    instance.shutdown().await;
}
