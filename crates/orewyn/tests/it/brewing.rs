//! Brewing stands: what a client sees, what is kept, and what a drunk potion does.

use crate::common::clock::{InGame, hurry};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{DataComponent, InteractionHand, PotionContents};
use orewyn::protocol::{PrefixedVec, VarInt};
use orewyn::tools::testclient::Effected;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use crate::common::building::{
    HOTBAR, assert_blocks, item, joined, registry_id, start, state_of, world,
};
use crate::common::inventory::{Player, some};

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
    instance.command("gamemode creative Ann");
    ann.wait(300).await;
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
    ann.wait(300).await;
    instance.command("gamemode survival Ann");
    ann.wait(300).await;
    ann.client.select_slot(0).await.unwrap();
    ann.use_on(FLOOR).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(STAND).await;
    assert_eq!(ann.opened.map(|o| o.1), Some(12));
    ann
}

/// Shift clicks the potion, the sugar and the blaze powder into the stand. The hotbar starts
/// at slot 32 of the window.
async fn fill(ann: &mut Player) {
    let window = ann.window();
    for slot in [33, 34, 35] {
        ann.click(window, slot, 0, ContainerInput::QuickMove).await;
    }
    ann.wait(1_000).await;
}

#[tokio::test]
async fn a_stand_brews_a_potion_that_a_player_drinks() {
    hurry();
    let instance = start(&world("survival", 0.5, None), "stone").await;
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
    assert_blocks(
        &ann.client,
        &[(
            STAND,
            state_of("brewing_stand[has_bottle_0=true,has_bottle_1=false,has_bottle_2=false]"),
        )],
    );
    ann.wait(21_000).await;
    assert_eq!(ann.screen().at(3), None);
    assert_eq!(ann.screen().at(0), some("potion", 1));
    // The potion goes to the last hotbar slot, which Ann holds.
    let window = ann.window();
    ann.click(window, 0, 0, ContainerInput::QuickMove).await;
    ann.wait(300).await;
    ann.close().await;
    ann.client
        .use_item(InteractionHand::MainHand, (0.0, 0.0), 100)
        .await
        .unwrap();
    let got = ann.client.effected_in(Duration::from_millis(2_500)).await;
    let got = got.unwrap();
    let speed = got.iter().find_map(|e| match *e {
        Effected::Started {
            effect: SPEED,
            duration,
            ..
        } => Some(duration),
        _ => None,
    });
    // Swiftness lasts three minutes.
    assert_eq!(speed, Some(3600), "{got:?}");
    // The empty bottle is where the potion was: the last hotbar slot of the window.
    ann.use_on(STAND).await;
    assert_eq!(ann.screen().at(40), some("glass_bottle", 1));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_brew_goes_on_after_a_restart() {
    hurry();
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = ann(&instance).await;
    fill(&mut ann).await;
    ann.wait(5_000).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    ann.wait(17_000).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(STAND).await;
    assert_eq!(ann.screen().at(3), None);
    assert_eq!(ann.screen().at(0), some("potion", 1));
    assert_eq!(ann.data.get(&1), Some(&19));
    instance.shutdown().await;
}

#[tokio::test]
async fn hoppers_feed_a_stand() {
    hurry();
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("setblock 2 63 0 brewing_stand");
    ann.wait(500).await;
    ann.use_on(STAND).await;
    // Nether wart from above is the ingredient, blaze powder from the side the fuel.
    instance.command(
        "setblock 2 64 0 hopper[facing=down]{Items:[{Slot:0b,id:\"minecraft:nether_wart\",count:1}]}",
    );
    instance.command(
        "setblock 3 63 0 hopper[facing=west]{Items:[{Slot:0b,id:\"minecraft:blaze_powder\",count:1}]}",
    );
    ann.wait(3_000).await;
    assert_eq!(ann.screen().at(3), some("nether_wart", 1));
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
    ann.wait(500).await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    ann.client.select_slot(0).await.unwrap();
    // South and down, at the water two blocks away. A click on the floor behind it, which
    // the client sends first, fills nothing by itself.
    ann.use_on([0, 62, 3]).await;
    ann.client
        .use_item(InteractionHand::MainHand, (0.0, 30.0), 2)
        .await
        .unwrap();
    ann.wait(500).await;
    assert_eq!(ann.own.total(item("potion")), 1);
    assert_blocks(&ann.client, &[([0, 63, 2], state_of("water"))]);
    instance.shutdown().await;
}
