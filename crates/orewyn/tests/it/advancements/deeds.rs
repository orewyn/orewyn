//! Enchanting, brewing, status effects and crossbows earn advancements (issue #982).

use crate::common::folders::vanilla_advancements;
use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, InteractionHand, PlayerActionKind};
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::{GROUND, earned, saved};
use crate::common::building::{joined, start, world};
use crate::common::inventory::Player;
use crate::common::setups::start_claiming;

/// Presses the first offer of an enchanting table, which costs a creative player nothing.
async fn enchant(instance: &Instance, ann: &mut Player) {
    instance.command("gamemode creative Ann");
    instance.command("give Ann enchanting_table");
    ann.wait(300).await;
    instance.command("give Ann stick");
    ann.wait(300).await;
    ann.client.select_slot(0).await.unwrap();
    ann.use_on(GROUND).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on([2, 63, 0]).await;
    let window = ann.window();
    // The item, the lapis lazuli, 27 main slots and the table's place in the hotbar.
    ann.click(window, 30, 0, ContainerInput::QuickMove).await;
    ann.until(|p| p.data.get(&0).is_some_and(|cost| *cost > 0))
        .await;
    ann.client.click_button(window, 0).await.unwrap();
    ann.wait(400).await;
    ann.close().await;
}

/// Places a brewing stand with a potion in its first bottle slot, and opens it.
async fn open_stand(instance: &Instance, ann: &mut Player) {
    instance.command(
        "setblock 2 63 0 brewing_stand{Items:[{Slot:0b,id:\"minecraft:potion\",count:1,\
         components:{\"minecraft:potion_contents\":{potion:\"minecraft:swiftness\"}}}]}",
    );
    ann.wait(400).await;
    ann.use_on([2, 63, 0]).await;
}

/// Takes a potion out of a bottle slot of a brewing stand.
async fn take_potion(instance: &Instance, ann: &mut Player) {
    open_stand(instance, ann).await;
    let window = ann.window();
    ann.click(window, 0, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    ann.close().await;
}

/// Loads a crossbow by holding it, then shoots it.
async fn shoot_crossbow(instance: &Instance, ann: &mut Player) {
    instance.command("gamemode survival Ann");
    instance.command("clear Ann");
    instance.command("give Ann crossbow");
    ann.wait(300).await;
    instance.command("give Ann arrow");
    ann.wait(300).await;
    ann.client.select_slot(0).await.unwrap();
    let hand = InteractionHand::MainHand;
    ann.client.use_item(hand, (0.0, 0.0), 1_000).await.unwrap();
    ann.wait(1_600).await;
    let release = PlayerActionKind::ReleaseUseItem;
    ann.client
        .dig(release, [0, 0, 0], BlockFace::Down, 0)
        .await
        .unwrap();
    ann.wait(500).await;
    ann.client.use_item(hand, (0.0, 0.0), 1_001).await.unwrap();
    ann.wait(500).await;
}

#[tokio::test]
async fn enchanting_brewing_effects_and_crossbows_earn_advancements() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    // A table that no plugin claims offers nothing.
    let config = world("survival", 0.5, Some(&folder));
    let (instance, _dir) = start_claiming("enchanting_table", "enchant", &config).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);

    enchant(&instance, &mut ann).await;
    take_potion(&instance, &mut ann).await;
    // Every effect that "A Furious Cocktail" asks for, so it takes all of them at once.
    for effect in [
        "fire_resistance",
        "freezing",
        "infested",
        "invisibility",
        "jump_boost",
        "night_vision",
        "oozing",
        "poison",
        "regeneration",
        "resistance",
        "slow_falling",
        "slowness",
        "speed",
        "strength",
        "water_breathing",
        "weakness",
        "weaving",
        "wind_charged",
    ] {
        instance.command(&format!("effect give Ann {effect} 60"));
    }
    ann.wait(400).await;
    shoot_crossbow(&instance, &mut ann).await;
    drop(ann);
    instance.shutdown().await;

    let saved = saved(&folder);
    for (advancement, criterion) in [
        ("story/enchant_item", "enchanted_item"),
        ("nether/brew_potion", "potion"),
        ("nether/all_potions", "all_effects"),
        ("adventure/ol_betsy", "shot_crossbow"),
    ] {
        earned(&saved, advancement, criterion);
    }
}

#[tokio::test]
async fn swapping_a_potion_on_the_cursor_takes_none() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let instance = start(&world("survival", 0.5, Some(&folder)), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("give Ann potion");
    ann.wait(300).await;
    ann.client.select_slot(8).await.unwrap();
    open_stand(&instance, &mut ann).await;
    let window = ann.window();
    // The first hotbar slot of the window, then the first bottle slot.
    ann.click(window, 32, 0, ContainerInput::Pickup).await;
    ann.click(window, 0, 0, ContainerInput::Pickup).await;
    ann.wait(400).await;
    ann.close().await;
    drop(ann);
    instance.shutdown().await;

    let saved = saved(&folder);
    let advancement = &saved["minecraft:nether/brew_potion"];
    assert!(advancement.is_null(), "{advancement:#}");
}
