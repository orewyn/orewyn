//! What players no longer get from the core: hunger, vanilla's recipes, unlocked recipes,
//! statistics and vanilla's advancements.

use crate::common::clock::InGame;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    ContainerInput, InteractionHand, PlayerActionKind,
};
use orewyn::tools::testclient::{BookSeen, Fought, TestClient};

use super::off;
use crate::advancements::Told;
use crate::common;
use crate::statistics::Screen;
use common::building::{dig, joined, start, world};
use common::inventory::{Player, some};
use common::plugins;
use common::worlds::{join, seen};

/// A survival player on stone with `part` off.
async fn without(part: &str) -> (Instance, TestClient) {
    let config = format!("{}{}", world("survival", 0.5, None), off(&[part]));
    let instance = start(&config, "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

async fn watch(client: &mut TestClient, ms: u64) -> Vec<Fought> {
    client.fought_in(Duration::from_millis(ms)).await.unwrap()
}

/// Eats the bread in the hand, which takes 32 ticks.
async fn eat(client: &mut TestClient) -> Vec<Fought> {
    client
        .use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    watch(client, 3_000).await
}

fn foods(got: &[Fought]) -> Vec<i32> {
    got.iter()
        .filter_map(|f| match f {
            Fought::Food { food, .. } => Some(*food),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn without_hunger_sprinting_takes_no_food() {
    let (instance, mut ann) = without("vanilla:hunger").await;
    watch(&mut ann, 200).await;
    ann.sprint(true).await.unwrap();
    // The move that costs the most exhaustion there is.
    ann.move_to(1000.5, 63.0, 0.5).await.unwrap();
    let got = watch(&mut ann, 2_000).await;
    assert!(foods(&got).iter().all(|&f| f == 20), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn without_hunger_a_plugin_still_hears_exertion_and_eating_feeds_nothing() {
    let dir = plugins::package_of("orewyn_test_hunger");
    let extra = format!(
        "gamemode = \"survival\"\n[worlds]\ndefault = \"orewyn:lobby\"\n\
         [worlds.\"orewyn:lobby\"]\nspawn = [0.5, 64.0, 0.5]\n{}",
        off(&["vanilla:hunger"])
    );
    let instance = plugins::start(&dir, &extra).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    watch(&mut ann, 1_000).await;
    ann.sprint(true).await.unwrap();
    ann.move_to(3.5, 64.0, 0.5).await.unwrap();
    let got = watch(&mut ann, 1_000).await;
    assert!(foods(&got).contains(&13), "{got:?}");

    ann.sprint(false).await.unwrap();
    instance.command("give Ann bread");
    watch(&mut ann, 500).await;
    let got = eat(&mut ann).await;
    assert!(got.contains(&Fought::Consumed), "{got:?}");
    assert!(foods(&got).iter().all(|&f| f == 13), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn without_crafting_a_log_in_the_grid_makes_nothing() {
    let (instance, ann) = without("vanilla:crafting").await;
    let mut ann = Player::new(ann);
    instance.command("give Ann oak_log");
    ann.until(|p| p.own.at(36).is_some()).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.wait(800).await;
    assert_eq!(ann.own.at(1), some("oak_log", 1));
    assert_eq!(ann.own.at(0), None);
    instance.shutdown().await;
}

#[tokio::test]
async fn without_the_recipe_book_nothing_is_unlocked() {
    let (instance, ann) = without("vanilla:recipe-book").await;
    let mut ann = Player::new(ann);
    ann.wait(1_000).await;
    ann.book.clear();
    instance.command("give Ann oak_log");
    ann.until(|p| p.own.at(36).is_some()).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.until(|p| p.own.at(0).is_some()).await;
    ann.click(0, 0, 0, ContainerInput::QuickMove).await;
    ann.wait(1_500).await;
    let unlocked = ann.book.iter().any(|b| match b {
        BookSeen::Added { recipes, .. } => !recipes.is_empty(),
        _ => false,
    });
    assert!(!unlocked, "{:?}", ann.book);
    instance.shutdown().await;
}

#[tokio::test]
async fn without_statistics_nothing_is_counted() {
    let (instance, mut ann) = without("vanilla:statistics").await;
    dig(&mut ann, PlayerActionKind::StartDestroyBlock, [1, 62, 0], 1).await;
    seen(&mut ann, 8_000).await;
    dig(&mut ann, PlayerActionKind::StopDestroyBlock, [1, 62, 0], 2).await;
    seen(&mut ann, 500).await;
    let screen = Screen::ask(&mut ann).await;
    assert_eq!(screen.custom("play_time"), None);
    assert_eq!(screen.of("mined", "minecraft:block", "stone"), None);
    instance.shutdown().await;
}

#[tokio::test]
async fn without_advancements_a_cobblestone_earns_none() {
    let (instance, mut ann) = without("vanilla:advancements").await;
    instance.command("give Ann cobblestone");
    // Not `seen`, which leaves advancements out.
    let got = ann.seen_in(Duration::from_secs(3)).await.unwrap();
    let mut told = Told::default();
    told.take(got);
    assert!(!told.has("story/mine_stone", "get_stone"));
    instance.shutdown().await;
}
