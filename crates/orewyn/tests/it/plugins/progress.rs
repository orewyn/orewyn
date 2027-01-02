//! `host:progress`: a plugin grants, revokes and reads advancements and statistics, hears of
//! their changes, stops an announcement and shows a toast.

use super::advancements::{Told, WORLD, heard};
use crate::common;
use crate::common::clock::{InGame, hurry};
use crate::common::recipes;
use crate::mobs_hurt::{next, spawned};

use common::building::{item, joined, with_mobs};
use common::folders::vanilla_advancements;
use common::inventory::Player;
use common::plugins;
use common::reload;
use common::scene;
use common::worlds::join;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{BookSeen, TestClient};
use std::time::Duration;

/// [`WORLD`] stored in the folder of `dir`, with a data pack of vanilla's advancements.
pub(super) fn with_vanillas_advancements(dir: &plugins::Dir) -> String {
    let folder = dir.path.join("world");
    vanilla_advancements(&folder);
    let path = folder.display().to_string();
    format!("{WORLD}storage = \"vanilla:anvil\"\npath = {path:?}\n")
}

/// Picks the slot that the plugin acts on, and gives what the client hears then.
async fn pick(client: &mut TestClient, slot: i16) -> Told {
    client.select_slot(slot).await.unwrap();
    heard(client, 1000).await
}

#[tokio::test]
async fn a_plugin_changes_advancements_and_statistics_and_shows_toasts() {
    hurry();
    let dir = scene::add(plugins::package_of("orewyn_test_progress"));
    let world = with_vanillas_advancements(&dir);
    let extra = format!("keep-alive-interval-ms = 100\n{}{world}", reload::FAST);
    let running = reload::start_on(dir, &extra, "stone").await;
    let mut ann = joined(&running.instance, "Ann").await;
    ann.seen_in(Duration::from_millis(1000)).await.unwrap();

    let told = pick(&mut ann, 1).await;
    let heard = "minecraft:story/mine_stone";
    let quiet = "minecraft:story/upgrade_tools";
    assert!(told.obtained.iter().any(|a| a == heard), "{told:?}");
    assert!(told.obtained.iter().any(|a| a == quiet), "{told:?}");
    assert!(told.says(&format!("done: {heard}")), "{told:?}");
    assert!(!told.says(&format!("done: {quiet}")), "{told:?}");
    let announced = |told: &Told| {
        let messages = told.messages.iter();
        messages
            .filter(|m| m.contains("chat.type.advancement"))
            .count()
    };
    assert_eq!(announced(&told), 1, "{told:?}");

    let told = pick(&mut ann, 2).await;
    assert!(told.says("done before: true"), "{told:?}");
    assert!(told.says(&format!("revoked: {heard}")), "{told:?}");

    let told = pick(&mut ann, 3).await;
    assert!(told.says("bells: 0"), "{told:?}");
    assert!(told.says("changed: 3 by 3"), "{told:?}");
    // The plugin added to each counter of time first.
    assert!(!told.says("time told:"), "{told:?}");
    let told = pick(&mut ann, 0).await;
    assert!(!told.says("bells:"), "{told:?}");
    let told = pick(&mut ann, 3).await;
    assert!(told.says("bells: 3"), "{told:?}");
    assert!(told.says("changed: 10 by 7"), "{told:?}");

    let told = pick(&mut ann, 4).await;
    assert_eq!(told.toasts, ["orewyn:toast"], "{told:?}");
    assert!(
        told.obtained.iter().any(|a| a == "orewyn:toast"),
        "{told:?}"
    );

    let told = pick(&mut ann, 6).await;
    assert!(!told.says("done: test:eye"), "{told:?}");
    assert!(!told.says("done: test:loot"), "another table: {told:?}");
    let told = pick(&mut ann, 5).await;
    assert!(told.says("done: test:eye"), "{told:?}");
    assert!(told.says("done: test:loot"), "{told:?}");

    let told = pick(&mut ann, 7).await;
    for why in [
        "no advancement `test:nowhere`",
        "has no criterion `nothing`",
        "no statistic `custom` of `test:made_up`",
        "no item `minecraft:no_such_item`",
        "the recipe book has no `test:no_recipe`",
        "done after: false",
    ] {
        assert!(told.says(why), "{why}: {told:?}");
    }
    running.shutdown().await;
}

/// Uses the entity and gives what the client hears then.
pub(super) async fn trade(client: &mut TestClient, entity: i32, hand: InteractionHand) -> Told {
    client.use_entity(entity, hand).await.unwrap();
    heard(client, 1000).await
}

#[tokio::test]
async fn a_trade_that_a_plugin_tells_of_counts_for_villager_trade_criteria() {
    let dir = scene::add(plugins::package_of("orewyn_test_progress"));
    let extra = format!("keep-alive-interval-ms = 100\n{}{WORLD}", reload::FAST);
    let running = reload::start_on(dir, &with_mobs(&extra), "stone").await;
    let (mut ann, _) = join(&running.instance, "Ann").await;
    ann.seen_for(Duration::from_millis(1000)).await.unwrap();

    let mut summoned = async |kind: &str, at: [f64; 3]| {
        scene::summon(&running.instance, kind, at, "");
        let seen = next(&mut ann, |s| !spawned(s, kind).is_empty()).await;
        spawned(&seen, kind)[0]
    };
    let trader = summoned("wandering_trader", [0.5, 63.0, 1.5]).await;
    let villager = summoned("villager", [1.5, 63.0, 0.5]).await;

    let done = "done: test:trade";
    let told = trade(&mut ann, trader, InteractionHand::OffHand).await;
    assert!(!told.says(done), "another type of villager: {told:?}");
    let told = trade(&mut ann, villager, InteractionHand::MainHand).await;
    assert!(!told.says(done), "another item: {told:?}");
    let told = trade(&mut ann, villager, InteractionHand::OffHand).await;
    assert!(told.says(done), "{told:?}");
    running.shutdown().await;
}

#[tokio::test]
async fn a_plugin_gives_and_takes_the_recipes_of_the_recipe_book() {
    let dir = scene::add(plugins::package_of("orewyn_test_progress"));
    let (_world, world) = recipes::given(WORLD);
    let extra = format!("keep-alive-interval-ms = 100\n{}{world}", reload::FAST);
    let running = reload::start_on(dir, &extra, "stone").await;
    let mut ann = Player::new(joined(&running.instance, "Ann").await);
    ann.synced().await;
    ann.book.clear();

    ann.client.select_slot(8).await.unwrap();
    let chest = item("chest");
    let added = |p: &Player| {
        p.book
            .iter()
            .find_map(|seen| match seen {
                BookSeen::Added {
                    replace: false,
                    recipes,
                } => recipes.iter().find(|r| r.result == Some((chest, 1))),
                _ => None,
            })
            .map(|r| r.id)
    };
    ann.until(|p| added(p).is_some()).await;
    let given = added(&ann).unwrap_or_else(|| panic!("{:?}", ann.book));

    ann.book.clear();
    ann.client.select_slot(0).await.unwrap();
    let taken =
        |p: &Player| matches!(p.book.last(), Some(BookSeen::Removed(ids)) if ids.contains(&given));
    ann.until(taken).await;
    running.shutdown().await;
}

#[tokio::test]
async fn a_plugin_shears_a_saddle_off_and_leaves_the_click_on_a_bare_mob_alone() {
    let dir = scene::add(plugins::package_of("orewyn_test_progress"));
    let world = with_vanillas_advancements(&dir);
    let extra = format!("keep-alive-interval-ms = 100\n{}{world}", reload::FAST);
    let running = reload::start_on(dir, &with_mobs(&extra), "stone").await;
    let (mut ann, _) = join(&running.instance, "Ann").await;
    scene::give(&running.instance, "Ann", "shears", 1);
    ann.seen_for(Duration::from_millis(1000)).await.unwrap();
    let saddled = "{NoAI:1b,Tame:1b,equipment:{saddle:{id:\"minecraft:saddle\",count:1}}}";
    scene::summon(&running.instance, "horse", [0.5, 63.0, 1.5], saddled);
    let seen = next(&mut ann, |s| !spawned(s, "horse").is_empty()).await;
    let horse = spawned(&seen, "horse")[0];
    // The plugin reads the mobs of the tick before.
    ann.seen_for(Duration::from_millis(500)).await.unwrap();

    // A use that nothing cancels tells of a trade, which completes this.
    let traded = "done: minecraft:adventure/trade";
    let told = trade(&mut ann, horse, InteractionHand::MainHand).await;
    assert!(told.says("done: test:shear"), "{told:?}");
    assert!(!told.says(traded), "{told:?}");

    // The plugin reads the mobs of the tick before.
    ann.seen_for(Duration::from_millis(500)).await.unwrap();
    let told = trade(&mut ann, horse, InteractionHand::MainHand).await;
    assert!(told.says(traded), "{told:?}");
    running.shutdown().await;
}
