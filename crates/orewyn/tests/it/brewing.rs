//! Brewing stands: what a client sees, what is kept, and what a drunk potion does.

use crate::common::clock::hurry;
use crate::common::recipes;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{DataComponent, InteractionHand, PotionContents};
use orewyn::protocol::{PrefixedVec, VarInt};
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::{Effected, TestClient};

use crate::common::building::{
    HOTBAR, assert_blocks, item, joined, registry_id, start, state_of, world,
};
use crate::common::clicks::game_mode;
use crate::common::inventory::{Player, some};
use crate::common::worlds::until;

// IDs in vanilla's mob effect registry.
const SPEED: i32 = 0;
const FLOOR: [i32; 3] = [2, 62, 0];
const STAND: [i32; 3] = [2, 63, 0];

fn potion(name: &str) -> Vec<DataComponent> {
    vec![DataComponent::PotionContents {
        value: PotionContents {
            potion: Some(VarInt(registry_id("potion", name))),
            custom_color: None,
            custom_effects: PrefixedVec::default(),
            custom_name: None,
        },
    }]
}

/// Ann in creative with a stand, an awkward potion, sugar and blaze powder in the hotbar,
/// then in survival.
async fn ann(instance: &Instance) -> Player {
    let mut ann = Player::new(joined(instance, "Ann").await);
    game_mode(instance, &mut ann, "Ann", "creative").await;
    let items = [
        ("brewing_stand", Vec::new()),
        ("potion", potion("awkward")),
        ("sugar", Vec::new()),
        ("blaze_powder", Vec::new()),
    ];
    for (slot, (name, components)) in (HOTBAR..).zip(items) {
        ann.client
            .set_creative_stack(slot, item(name), 1, components)
            .await
            .unwrap();
    }
    // The stacks are there once a use after them, with the empty hand, is acknowledged.
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(FLOOR).await;
    game_mode(instance, &mut ann, "Ann", "survival").await;
    ann.client.select_slot(0).await.unwrap();
    ann.use_on(FLOOR).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(STAND).await;
    ann.until(|p| p.opened.is_some()).await;
    assert_eq!(ann.opened.map(|o| o.1), Some(12));
    ann
}

/// Shift clicks the potion, the sugar and the blaze powder into the stand. The hotbar starts
/// at slot 32 of the window. Returns once the stand brews.
async fn fill(ann: &mut Player) {
    let window = ann.window();
    for slot in [33, 34, 35] {
        ann.click(window, slot, 0, ContainerInput::QuickMove).await;
    }
    let bottle = some("potion", 1);
    ann.until(|p| {
        p.shows(&[(0, bottle)])
            && p.data.get(&0).is_some_and(|t| (1..400).contains(t))
            && p.data.get(&1) == Some(&19)
            && p.data.get(&2) == Some(&400)
            && p.data.get(&3) == Some(&20)
    })
    .await;
}

#[tokio::test]
async fn a_stand_brews_a_potion_that_a_player_drinks() {
    hurry();
    let (_world, config) = recipes::given(&world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = ann(&instance).await;
    fill(&mut ann).await;
    // Time left, fuel left, the whole brew and the whole fuel.
    let data = |ann: &Player, at| ann.data.get(&at).copied();
    assert!(
        data(&ann, 0).is_some_and(|t| (1..400).contains(&t)),
        "{:?}",
        ann.data
    );
    assert_eq!(data(&ann, 1), Some(19));
    assert_eq!(data(&ann, 2), Some(400));
    assert_eq!(data(&ann, 3), Some(20));
    let one = state_of("brewing_stand[has_bottle_0=true,has_bottle_1=false,has_bottle_2=false]");
    ann.until(|p| p.client.block_at(2, 63, 0) == one).await;
    assert_blocks(&ann.client, &[(STAND, one)]);
    ann.until_shows(&[(3, None), (0, some("potion", 1))]).await;
    // The potion goes to the last hotbar slot, which Ann holds.
    let window = ann.window();
    ann.click(window, 0, 0, ContainerInput::QuickMove).await;
    ann.until_shows(&[(0, None), (40, some("potion", 1))]).await;
    ann.close().await;
    ann.client
        .use_item(InteractionHand::MainHand, (0.0, 0.0), 100)
        .await
        .unwrap();
    let started = |e: &Effected| match *e {
        Effected::Started {
            effect: SPEED,
            duration,
            ..
        } => Some(duration),
        _ => None,
    };
    let read = async |c: &mut TestClient, time| c.effected_for(time).await;
    let drunk = |got: &[Effected]| got.iter().any(|e| started(e).is_some());
    let got = until(&mut ann.client, read, drunk).await;
    let speed = got.iter().find_map(started);
    // Swiftness lasts three minutes.
    assert_eq!(speed, Some(3600), "{got:?}");
    // The empty bottle is where the potion was: the last hotbar slot of the window.
    ann.use_on(STAND).await;
    ann.until_shows(&[(40, some("glass_bottle", 1))]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_brew_goes_on_after_a_restart() {
    hurry();
    let dir = tempfile::tempdir().unwrap();
    recipes::pack(&dir.path().join("world"));
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = ann(&instance).await;
    fill(&mut ann).await;
    // A quarter of the brew is done.
    ann.until(|p| p.data.get(&0).is_some_and(|t| (1..=300).contains(t)))
        .await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(STAND).await;
    ann.until(|p| p.open.is_some() && p.data.contains_key(&0) && p.data.contains_key(&1))
        .await;
    // The brew goes on where it was: it does not start over.
    let left = ann.data[&0];
    assert!(left <= 300, "{:?}", ann.data);
    ann.until_shows(&[(3, None), (0, some("potion", 1))]).await;
    assert_eq!(ann.data.get(&1), Some(&19));
    instance.shutdown().await;
}

#[tokio::test]
async fn hoppers_feed_a_stand() {
    hurry();
    let (_world, config) = recipes::given(&world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("setblock 2 63 0 brewing_stand");
    let stand = state_of("brewing_stand");
    ann.until(|p| p.client.block_at(2, 63, 0) == stand).await;
    ann.use_on(STAND).await;
    // Nether wart from above is the ingredient, blaze powder from the side the fuel.
    instance.command(
        "setblock 2 64 0 hopper[facing=down]{Items:[{Slot:0b,id:\"minecraft:nether_wart\",count:1}]}",
    );
    instance.command(
        "setblock 3 63 0 hopper[facing=west]{Items:[{Slot:0b,id:\"minecraft:blaze_powder\",count:1}]}",
    );
    let wart = some("nether_wart", 1);
    ann.until(|p| p.shows(&[(3, wart)]) && p.data.get(&1) == Some(&20))
        .await;
    assert_eq!(ann.screen().at(3), wart);
    assert_eq!(ann.data.get(&1), Some(&20), "{:?}", ann.data);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bottle_fills_at_water() {
    hurry();
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("give Ann glass_bottle");
    instance.command("setblock 0 63 2 water");
    let (bottle, water) = (item("glass_bottle"), state_of("water"));
    ann.until(|p| p.own.total(bottle) == 1 && p.client.block_at(0, 63, 2) == water)
        .await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    ann.client.select_slot(0).await.unwrap();
    // South and down, at the water two blocks away. A click on the floor behind it, which
    // the client sends first, fills nothing by itself.
    ann.use_on([0, 62, 3]).await;
    ann.client
        .use_item(InteractionHand::MainHand, (0.0, 30.0), 2)
        .await
        .unwrap();
    let potion = item("potion");
    ann.until(|p| p.own.total(potion) == 1).await;
    ann.stays(300, |p| p.client.block_at(0, 63, 2) == water)
        .await;
    instance.shutdown().await;
}
