//! The trade screen of `host:menus`: a plugin opens it on its mob with its own offers, the
//! items move as on a villager's screen, and the plugin hears each trade.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{item, registry_id};
use common::inventory::Player;
use common::plugins;
use common::worlds::{TWO_WORLDS, entity_kind, join, others_until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::protocol::generated::play::clientbound::MerchantOffers;
use orewyn::tools::testclient::protocol::generated::types::{ContainerInput, InteractionHand};

/// An instance with Ann, who has `wheat` wheat and the trade screen open.
async fn open(wheat: u8) -> (Instance, Player) {
    let instance = plugins::start(&plugins::package_of("orewyn_test_trades"), TWO_WORLDS).await;
    let mut ann = join(&instance, "Ann").await.0;
    // The lobby puts its players in spectator mode, which trades with nobody.
    instance.command("gamemode survival Ann");
    instance.command(&format!("give Ann wheat {wheat}"));
    let wanted = entity_kind("villager");
    let of = |o: &Other| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    };
    let got = others_until(&mut ann, |got| got.iter().any(|o| of(o).is_some())).await;
    let mob = got.iter().find_map(of).unwrap();
    ann.use_entity(mob, InteractionHand::MainHand)
        .await
        .unwrap();
    let mut ann = Player::new(ann);
    ann.until(|p| p.open.is_some() && p.client.merchant_offers().is_some())
        .await;
    assert_eq!(
        ann.opened.expect("a screen").1,
        registry_id("menu", "merchant")
    );
    (instance, ann)
}

fn offers(player: &Player) -> &MerchantOffers {
    player.client.merchant_offers().expect("a list")
}

/// Waits until the chat holds `wanted`.
async fn hears(player: &mut Player, wanted: &str) {
    let mut heard = Vec::new();
    for _ in 0..100 {
        heard.extend(player.wait(100).await);
        if heard.iter().any(|m| m == wanted) {
            return;
        }
    }
    panic!("no {wanted:?} in {heard:?}");
}

/// Picks the first offer and shift-clicks its result.
async fn buy_all(player: &mut Player) {
    player.client.select_trade(0).await.unwrap();
    player.until(|p| p.screen().at(2).is_some()).await;
    let window = player.window();
    player.click(window, 2, 0, ContainerInput::QuickMove).await;
}

/// How many of two items the open screen and the cursor hold.
fn held(player: &Player, a: &str, b: &str) -> (i32, i32) {
    let screen = player.screen();
    (screen.total(item(a)), screen.total(item(b)))
}

#[tokio::test]
async fn a_plugin_hears_a_trade_and_changes_the_offers_of_the_open_screen() {
    let (instance, mut ann) = open(20).await;
    let list = offers(&ann);
    assert_eq!((list.offers.len(), list.villager_level.0), (2, 1));
    let first = &list.offers[0];
    assert_eq!(
        (first.cost_a.item.0, first.cost_a.count.0, first.max_uses),
        (item("wheat"), 4, 2)
    );
    let window = ann.window();

    buy_all(&mut ann).await;
    hears(&mut ann, "trade 1 0 2").await;
    ann.until(|p| offers(p).offers.len() == 3).await;

    let list = offers(&ann);
    assert_eq!(
        (list.offers[0].uses, list.offers[0].out_of_stock),
        (2, true)
    );
    assert_eq!(list.villager_xp.0, 2);
    assert_eq!(ann.window(), window);
    // Used up: the payment that is left buys nothing.
    assert_eq!(ann.screen().at(2), None);
    assert_eq!(held(&ann, "wheat", "emerald"), (12, 2));

    ann.client.close_window(window).await.unwrap();
    hears(&mut ann, "closed 1").await;
    assert_eq!(ann.own.total(item("wheat")), 12, "no item is lost");
    assert_eq!(ann.own.total(item("emerald")), 2, "no item is lost");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_screen_closes_with_the_payment_given_back_when_the_mob_is_gone() {
    let (instance, mut ann) = open(20).await;
    buy_all(&mut ann).await;
    hears(&mut ann, "trade 1 0 2").await;
    // One emerald for one bread, then the plugin takes the trader away.
    ann.client.select_trade(1).await.unwrap();
    ann.until(|p| p.screen().at(2).is_some_and(|s| s.item == item("bread")))
        .await;
    let window = ann.window();
    ann.click(window, 2, 0, ContainerInput::Pickup).await;
    // One emerald is still in the payment slot and the bread on the cursor.
    hears(&mut ann, "closed 1").await;
    let own = |name| ann.own.total(item(name));
    assert_eq!((own("wheat"), own("bread"), own("emerald")), (12, 1, 1));
    instance.shutdown().await;
}
