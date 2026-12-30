//! Trading with a villager: what a client sees on its screen, pays and gets, and what the
//! villager keeps of it.

use std::path::Path;

use crate::common;

use common::building::{item, registry_id, start, world};
use common::inventory::{Player, some};
use common::worlds::{entity_kind, join, others_until, until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::play::clientbound::MerchantOffers;
use orewyn::tools::testclient::protocol::generated::types::{ContainerInput, InteractionHand};
use orewyn::tools::testclient::{Other, Seen, TestClient};

/// A farmer one trade short of level 2, whose one offer is sought after: 20 wheat cost 40.
const FARMER: &str = r#"{Xp:8,VillagerData:{profession:"minecraft:farmer",level:1,type:"minecraft:plains"},Offers:{Recipes:[{buy:{id:"minecraft:wheat",count:20},sell:{id:"minecraft:emerald",count:1},maxUses:2,xp:2,priceMultiplier:0.05f,demand:20}]}}"#;

/// An instance on the save of `dir` with Ann in it.
async fn open(dir: &Path) -> (Instance, TestClient) {
    let save = dir.join("world");
    let instance = start(&world("survival", 0.5, Some(&save)), "stone").await;
    // Nothing is read yet, so a saved villager is still to be seen.
    let ann = join(&instance, "Ann").await.0;
    (instance, ann)
}

/// The entity ID of the villager that `client` sees.
async fn villager(client: &mut TestClient) -> i32 {
    let wanted = entity_kind("villager");
    let of = |o: &Other| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    };
    let got = others_until(client, |got| got.iter().any(|o| of(o).is_some())).await;
    got.iter().find_map(of).unwrap()
}

/// Uses the villager, and waits for its screen and its list.
async fn trade(mut client: TestClient) -> Player {
    let mob = villager(&mut client).await;
    client
        .use_entity(mob, InteractionHand::MainHand)
        .await
        .unwrap();
    let mut player = Player::new(client);
    player
        .until(|p| p.open.is_some() && p.client.merchant_offers().is_some())
        .await;
    assert_eq!(
        player.opened.expect("a screen").1,
        registry_id("menu", "merchant")
    );
    player
}

fn offers(player: &Player) -> &MerchantOffers {
    player.client.merchant_offers().expect("a list")
}

#[tokio::test]
async fn a_farmer_sells_at_its_price_until_the_offer_locks_and_keeps_that() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, ann) = open(dir.path()).await;
    instance.command("give Ann wheat 128");
    instance.command(&format!("summon villager 2.5 63 0.5 {FARMER}"));
    let mut ann = trade(ann).await;
    let list = offers(&ann);
    assert_eq!((list.villager_level.0, list.villager_xp.0), (1, 8));
    let offer = &list.offers[0];
    assert_eq!(
        (offer.cost_a.item.0, offer.cost_a.count.0),
        (item("wheat"), 20)
    );
    assert_eq!((offer.demand, offer.uses, offer.max_uses), (20, 0, 2));
    let window = ann.window();

    ann.client.select_trade(0).await.unwrap();
    ann.until(|p| p.screen().at(2) == some("emerald", 1)).await;
    assert_eq!(ann.screen().at(0), some("wheat", 64));
    ann.click(window, 2, 0, ContainerInput::Pickup).await;
    // The price is 40, so 24 stay and pay for no other.
    ann.until(|p| p.screen().at(0) == some("wheat", 24)).await;
    assert_eq!(ann.screen().cursor, some("emerald", 1));
    assert_eq!(ann.screen().at(2), None);
    ann.until(|p| offers(p).villager_level.0 == 2).await;
    let list = offers(&ann);
    assert_eq!(list.villager_xp.0, 10);
    // The farmer's second level draws two offers more.
    assert_eq!(list.offers.len(), 3);
    assert_eq!(
        (list.offers[0].uses, list.offers[0].out_of_stock),
        (1, false)
    );
    // The trade and the new level leave orbs.
    ann.until(|p| p.experience.is_some_and(|(_, total)| total >= 8))
        .await;

    ann.client.select_trade(0).await.unwrap();
    ann.until(|p| p.screen().at(2) == some("emerald", 1)).await;
    ann.click(window, 2, 0, ContainerInput::Pickup).await;
    ann.until(|p| offers(p).offers[0].out_of_stock && p.screen().at(2).is_none())
        .await;
    assert_eq!(ann.screen().cursor, some("emerald", 2));
    ann.client.select_trade(0).await.unwrap();
    ann.stays(500, |p| p.screen().at(2).is_none()).await;
    ann.close().await;
    drop(ann);
    instance.shutdown().await;

    let (instance, ann) = open(dir.path()).await;
    let ann = trade(ann).await;
    let list = offers(&ann);
    assert_eq!((list.villager_level.0, list.villager_xp.0), (2, 12));
    assert_eq!(list.offers.len(), 3);
    assert_eq!(
        (list.offers[0].uses, list.offers[0].out_of_stock),
        (2, true)
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_new_farmer_draws_two_offers_of_its_level() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, ann) = open(dir.path()).await;
    instance.command(
        r#"summon villager 2.5 63 0.5 {VillagerData:{profession:"minecraft:farmer",level:1}}"#,
    );
    let ann = trade(ann).await;
    let list = offers(&ann);
    assert_eq!(list.offers.len(), 2);
    let wants = ["wheat", "potato", "carrot", "beetroot", "emerald"].map(item);
    for offer in list.offers.iter() {
        assert!(wants.contains(&offer.cost_a.item.0), "{offer:?}");
        assert_eq!(offer.max_uses, 16);
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_villager_without_a_job_opens_no_screen() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = open(dir.path()).await;
    instance.command("summon villager 2.5 63 0.5");
    let mob = villager(&mut ann).await;
    ann.use_entity(mob, InteractionHand::MainHand)
        .await
        .unwrap();
    let mut ann = Player::new(ann);
    // The instance takes this click after that on the villager.
    ann.use_on([0, 62, 0]).await;
    ann.stays(1000, |p| p.opened.is_none()).await;
    instance.shutdown().await;
}

/// A screen that stayed open through the switch to spectator takes no payment (#1944).
#[tokio::test]
async fn a_spectator_selects_no_trade() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, ann) = open(dir.path()).await;
    instance.command("give Ann wheat 64");
    instance.command(&format!("summon villager 2.5 63 0.5 {FARMER}"));
    let mut ann = trade(ann).await;
    instance.command("gamemode spectator Ann");
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let spectates = |s: &Seen| matches!(s, Seen::GameMode(3));
    let got = until(&mut ann.client, read, |got| got.iter().any(spectates)).await;
    assert!(got.iter().any(spectates), "{got:?}");
    ann.take(got);

    ann.client.select_trade(0).await.unwrap();
    let unpaid = |p: &Player| (p.screen().at(0), p.screen().at(2)) == (None, None);
    ann.stays(500, unpaid).await;
    instance.shutdown().await;
}
