//! What players no longer get from the core: hunger, unlocked recipes,
//! statistics and vanilla's advancements.

use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::recipes;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    ContainerInput, InteractionHand, PlayerActionKind,
};
use orewyn::tools::testclient::{BookSeen, Fought, Seen, TestClient};

use super::off;
use crate::advancements::Told;
use crate::common;
use crate::statistics::Screen;
use common::building::{dig, item, joined, world};
use common::inventory::{Player, some};
use common::plugins;
use common::worlds::{join, seen, until};

/// A survival player on stone with `part` off.
async fn without(part: &str) -> (Instance, TestClient) {
    let config = format!("{}{}", world("survival", 0.5, None), off(&[part]));
    let instance = scene::start(&config, "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

async fn watch(client: &mut TestClient, ms: u64) -> Vec<Fought> {
    client.fought_in(Duration::from_millis(ms)).await.unwrap()
}

/// What the client sees of the fight until `done` holds for all of it.
async fn fought_until(client: &mut TestClient, done: impl Fn(&[Fought]) -> bool) -> Vec<Fought> {
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    until(client, read, done).await
}

/// `nothing_for` for what the client sees of the fight.
async fn never_fought(client: &mut TestClient, ms: u64, wrong: impl Fn(&Fought) -> bool) {
    let got = watch(client, ms);
    got.await.iter().for_each(|f| assert!(!wrong(f), "{f:?}"));
}

/// Whether the client is told in `time` that the cobblestone earned an advancement.
async fn told_within(client: &mut TestClient, told: &mut Told, time: Duration) -> bool {
    let end = clock::now() + time;
    while clock::now() < end {
        let got = client.seen_in(Duration::from_millis(100)).await.unwrap();
        for seen in got {
            told.take(vec![seen]);
            if told.has("story/mine_stone", "get_stone") {
                return true;
            }
        }
    }
    false
}

/// Eats the bread in the hand, which takes 32 ticks.
async fn eat(client: &mut TestClient) -> Vec<Fought> {
    client
        .use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    fought_until(client, |got| got.contains(&Fought::Consumed)).await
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
    let hungry = |f: &Fought| matches!(f, Fought::Food { food, .. } if *food != 20);
    never_fought(&mut ann, 2_000, hungry).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn without_hunger_a_plugin_still_hears_exertion_and_eating_feeds_nothing() {
    let dir = scene::add(plugins::package_of("orewyn_test_hunger"));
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
    let got = fought_until(&mut ann, |got| foods(got).contains(&13)).await;
    assert!(foods(&got).contains(&13), "{got:?}");

    ann.sprint(false).await.unwrap();
    scene::give(&instance, "Ann", "bread", 1);
    watch(&mut ann, 500).await;
    let got = eat(&mut ann).await;
    assert!(got.contains(&Fought::Consumed), "{got:?}");
    assert!(foods(&got).iter().all(|&f| f == 13), "{got:?}");
    let fed = |f: &Fought| matches!(f, Fought::Food { food, .. } if *food != 13);
    never_fought(&mut ann, 500, fed).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn with_no_plugin_a_log_in_the_grid_makes_nothing() {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    scene::give(&instance, "Ann", "oak_log", 1);
    ann.until(|p| p.own.at(36).is_some()).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.until(|p| p.own.at(1) == some("oak_log", 1)).await;
    ann.stays(800, |p| {
        p.own.at(1) == some("oak_log", 1) && p.own.at(0).is_none()
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn without_the_recipe_book_nothing_is_unlocked() {
    let (_world, config) = recipes::given(&world("survival", 0.5, None));
    let instance = scene::start(&(config + &off(&["vanilla:recipe-book"])), "stone").await;
    let ann = joined(&instance, "Ann").await;
    let mut ann = Player::new(ann);
    ann.wait(1_000).await;
    ann.book.clear();
    scene::give(&instance, "Ann", "oak_log", 1);
    ann.until(|p| p.own.at(36).is_some()).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.until(|p| p.own.at(0).is_some()).await;
    ann.click(0, 0, 0, ContainerInput::QuickMove).await;
    ann.until(|p| p.own.at(0).is_none()).await;
    ann.stays(1_500, |p| {
        !p.book.iter().any(|b| match b {
            BookSeen::Added { recipes, .. } => !recipes.is_empty(),
            _ => false,
        })
    })
    .await;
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
    scene::give(&instance, "Ann", "cobblestone", 1);
    // Not `seen`, which leaves advancements out.
    let cobblestone = item("cobblestone");
    let given = |s: &Seen| matches!(s, Seen::Screen(s) if s.total(cobblestone) > 0);
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let got = until(&mut ann, read, |got| got.iter().any(given)).await;
    assert!(got.iter().any(given), "{got:?}");
    let mut told = Told::default();
    told.take(got);
    assert!(!told.has("story/mine_stone", "get_stone"));
    assert!(!told_within(&mut ann, &mut told, Duration::from_secs(3)).await);
    instance.shutdown().await;
}
