//! What a glide costs the elytra (issue #3145).

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use common::answers::answered;
use common::building::{HOTBAR, handled, until_holds};
use common::clients::only;
use common::inventory::Player;
use common::lists::Lists;
use common::scene;
use common::worlds::join;

/// An adventure world, void.
const WORLD: &str = "[worlds]\ndefault = \"orewyn:lobby\"\n\
    [worlds.\"orewyn:lobby\"]\nspawn = [0.5, 64.0, 0.5]\ngame-mode = \"adventure\"\n";

/// The chest slot of the player's own window.
const CHEST: usize = 6;

/// Ann, an operator, who wears `elytra`.
async fn wearer(name: &str, elytra: &str) -> (Instance, TestClient, Lists) {
    let lists = Lists::new(name);
    let config = format!("{}{WORLD}", lists.toml());
    let instance = common::plugins::start(&scene::add(only("")), &config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    scene::give(&instance, "Ann", elytra, 1);
    until_holds(&mut ann, HOTBAR, "elytra").await;
    ann.click(0, HOTBAR, 0, ContainerInput::QuickMove)
        .await
        .unwrap();
    handled(&mut ann).await;
    (instance, ann, lists)
}

async fn game_time(client: &mut TestClient) -> u64 {
    let got = answered(client, "time query gametime").await;
    let time = got.iter().find_map(|s| match s {
        Seen::Message(text) => text.split("The time is ").nth(1),
        _ => None,
    });
    let digits: String = time
        .unwrap_or_else(|| panic!("no time in {got:?}"))
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().unwrap()
}

fn damage(player: &Player) -> Option<i32> {
    player.own.at(CHEST).map(|s| s.damage)
}

#[tokio::test]
async fn a_glide_wears_the_elytra_every_20_ticks_and_ends_before_it_breaks() {
    // Two points of 432 are left to take before the last one.
    let (instance, mut ann, _lists) = wearer("elytra-wears", "elytra[damage=429]").await;
    let before = game_time(&mut ann).await;
    ann.glide().await.unwrap();
    let mut ann = Player::new(ann);
    ann.until(|p| damage(p) == Some(431)).await;
    let ticks = game_time(&mut ann.client).await - before;
    assert!(ticks >= 40, "two points in {ticks} ticks");
    // The glide is over, so nothing wears it further.
    ann.stays(1500, |p| damage(p) == Some(431)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn unbreaking_spares_the_elytra_of_a_glider() {
    // At this level a point of wear is taken once in 256 times.
    let elytra = "elytra[damage=430,enchantments={\"minecraft:unbreaking\":255}]";
    let (instance, mut ann, _lists) = wearer("elytra-spared", elytra).await;
    ann.glide().await.unwrap();
    let mut ann = Player::new(ann);
    // Long enough for two points without Unbreaking.
    ann.stays(2500, |p| damage(p) != Some(431)).await;
    instance.shutdown().await;
}
