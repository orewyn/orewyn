//! Other gear on a player for chosen viewers (ADR-3727).

use crate::common;

use common::building::item;
use common::clients::only;
use common::plugins;
use common::scene;
use common::worlds::{TWO_WORLDS, join, others_until};
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

const MAIN_HAND: u8 = 0;
const CHEST: u8 = 4;
const HEAD: u8 = 5;

/// What the slots of `id` were last said to hold, by slot; `None` inside is an empty one.
fn told(got: &[Other], id: i32) -> Vec<(u8, Option<i32>)> {
    got.iter()
        .filter_map(|o| match o {
            Other::Equipped { id: of, slots } if *of == id => Some(slots.clone()),
            _ => None,
        })
        .flatten()
        .collect()
}

/// Reads until the client was told all of `wanted` of `id`, and gives all that it was told.
async fn until_told(
    client: &mut TestClient,
    id: i32,
    wanted: &[(u8, Option<i32>)],
) -> Vec<(u8, Option<i32>)> {
    let done = |got: &[Other]| wanted.iter().all(|w| told(got, id).contains(w));
    let got = others_until(client, done).await;
    assert!(done(&got), "{wanted:?}: {got:?}");
    told(&got, id)
}

#[tokio::test]
async fn two_viewers_get_different_gear_of_the_same_player() {
    let config = TWO_WORLDS.replace("spectator", "survival");
    let instance = plugins::start(&scene::add(only("test:hide")), &config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, joined) = join(&instance, "Bob").await;
    let (mut carl, _) = join(&instance, "Carl").await;
    let id = joined.entity_id;
    let [helmet, wool, sword] = ["leather_helmet", "red_wool", "iron_sword"].map(item);

    ann.command("vis dress Bob red_wool").await.unwrap();
    until_told(&mut ann, id, &[(HEAD, Some(wool)), (CHEST, None)]).await;

    // Bob puts on a helmet: Carl sees it, Ann keeps seeing the wool.
    scene::give(&instance, "Bob", "leather_helmet", 1);
    until_told(&mut carl, id, &[(MAIN_HAND, Some(helmet))]).await;
    bob.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    let carls = until_told(&mut carl, id, &[(HEAD, Some(helmet))]).await;
    assert!(!carls.contains(&(HEAD, Some(wool))), "{carls:?}");
    scene::give(&instance, "Bob", "iron_sword", 1);
    let anns = until_told(&mut ann, id, &[(MAIN_HAND, Some(sword))]).await;
    assert!(
        anns.iter()
            .all(|&(slot, of)| slot != HEAD || of == Some(wool)),
        "{anns:?}"
    );

    // Bob leaves Ann's view and comes back: still the wool, never the helmet.
    ann.command("vis hide Bob").await.unwrap();
    let removed = |got: &[Other]| {
        got.iter()
            .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&id)))
    };
    let got = others_until(&mut ann, removed).await;
    assert!(removed(&got), "{got:?}");
    ann.command("vis show Bob").await.unwrap();
    let again = [(HEAD, Some(wool)), (CHEST, None), (MAIN_HAND, Some(sword))];
    let anns = until_told(&mut ann, id, &again).await;
    assert!(!anns.contains(&(HEAD, Some(helmet))), "{anns:?}");

    // For everyone, then the end of what Ann alone was shown.
    ann.command("vis arm Bob red_wool").await.unwrap();
    until_told(&mut ann, id, &[(MAIN_HAND, Some(wool))]).await;
    until_told(&mut carl, id, &[(MAIN_HAND, Some(wool))]).await;
    ann.command("vis undress Bob").await.unwrap();
    until_told(
        &mut ann,
        id,
        &[(HEAD, Some(helmet)), (MAIN_HAND, Some(sword))],
    )
    .await;
    instance.shutdown().await;
}
