//! `host:inventory`: a plugin gives a kit, reads it back, takes from it and clears it, fills a
//! chest, and edits during clicks without duplicating an item.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{item, providers};
use common::inventory::{Player, some};
use common::plugins::{self, Dir};
use common::worlds::join;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

/// A flat survival world with a floor under the chest.
const WORLD: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
    game-mode = \"survival\"\ngenerator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n";
const CHEST: [i32; 3] = [2, 63, 0];

/// The instance, and the plugin directory that it watches.
async fn start(plugin: &str) -> (Instance, Dir) {
    common::logs::capture();
    let other = if plugin == "test:kit" {
        "test:editor"
    } else {
        "test:kit"
    };
    let dir = plugins::package_of("orewyn_test_inventory")
        .toggle(plugin, true)
        .toggle(other, false);
    let config = plugins::config(&dir, WORLD);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    (instance, dir)
}

/// Says a word to the plugin and returns the messages that answer it.
async fn heard(ann: &mut Player, word: &str) -> Vec<String> {
    ann.client.say(word).await.unwrap();
    let mut told = ann.wait(500).await;
    told.retain(|m| !m.starts_with('<'));
    told
}

/// What [`heard`] returns, as one text.
async fn say(ann: &mut Player, word: &str) -> String {
    heard(ann, word).await.join("\n")
}

#[tokio::test]
async fn a_plugin_gives_a_kit_reads_it_back_and_clears_it() {
    let (instance, _dir) = start("test:kit").await;
    let (client, _) = join(&instance, "Ann").await;
    let mut ann = Player::new(client);
    ann.wait(300).await;

    // The kit's armour earns an advancement, which the chat tells of; the plugin says nothing.
    let answer = heard(&mut ann, "kit").await;
    assert!(
        matches!(&answer[..], [only] if only.starts_with("chat.type.advancement.task(Ann,")),
        "{answer:?}"
    );
    // The client sees it: the helmet worn, the items in the hotbar.
    assert_eq!(
        ann.own.at(5).map(|s| (s.item, s.damage)),
        Some((item("iron_helmet"), 3))
    );
    assert_eq!(ann.own.at(36), some("bread", 16));
    assert_eq!(ann.own.at(37), some("player_head", 1));
    assert_eq!(
        say(&mut ann, "read").await,
        "held 2: 5 minecraft:iron_helmet 1 ; 36 minecraft:bread 16 Lunch; \
         37 minecraft:player_head 1 "
    );

    say(&mut ann, "take").await;
    assert_eq!(ann.own.at(36), some("bread", 6));

    say(&mut ann, "strip").await;
    assert_eq!(ann.own.slots, []);
    assert_eq!(say(&mut ann, "read").await, "held 2: ");

    let refused = say(&mut ann, "wrong").await;
    assert!(refused.contains("count of 1 to 64"), "{refused}");
    assert!(refused.contains("no item `no_such_item`"), "{refused}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_fills_a_chest_that_players_see() {
    let (instance, _dir) = start("test:kit").await;
    let (client, _) = join(&instance, "Ann").await;
    let mut ann = Player::new(client);
    let none = say(&mut ann, "look").await;
    assert!(none.contains("no container"), "{none}");

    instance.command("setblock 2 63 0 chest");
    ann.wait(300).await;
    ann.use_on(CHEST).await;
    say(&mut ann, "fill").await;
    assert_eq!(ann.screen().at(0), some("diamond", 5));
    assert_eq!(ann.screen().at(26), some("stone", 64));
    assert_eq!(
        say(&mut ann, "look").await,
        "27: 0 minecraft:diamond 5 Gem; 26 minecraft:stone 64 "
    );
    say(&mut ann, "empty").await;
    assert_eq!(say(&mut ann, "look").await, "27: ");
    instance.shutdown().await;
}

/// A small fixed generator, so that the clicks are the same in every run.
fn next(state: &mut u32) -> u32 {
    *state ^= *state << 13;
    *state ^= *state >> 17;
    *state ^= *state << 5;
    *state
}

#[tokio::test]
async fn a_plugin_that_edits_during_clicks_duplicates_nothing() {
    let (instance, _dir) = start("test:editor").await;
    let (client, _) = join(&instance, "Ann").await;
    let mut ann = Player::new(client);
    ann.wait(300).await;
    instance.command("setblock 2 63 0 chest");
    instance.command("give Ann diamond 40");
    instance.command("give Ann emerald 7");
    ann.wait(400).await;
    ann.use_on(CHEST).await;
    let window = ann.window();

    let modes = [
        (ContainerInput::Pickup, 0),
        (ContainerInput::Pickup, 1),
        (ContainerInput::QuickMove, 0),
        (ContainerInput::Swap, 2),
        (ContainerInput::PickupAll, 0),
    ];
    let mut state = 0x9e37_79b9;
    for round in 0..150 {
        // The first stacks, then clicks around them: the chest's top row and the hotbar.
        let at = next(&mut state) % 12;
        let slot = i16::try_from(if at < 3 { at } else { 51 + at }).unwrap();
        let (input, button) = modes[next(&mut state) as usize % modes.len()];
        ann.click(window, slot, button, input).await;
        // Several clicks often arrive in one tick.
        if round % 3 == 0 {
            ann.wait(60).await;
        }
    }
    ann.wait(500).await;
    ann.close().await;
    ann.use_on(CHEST).await;
    let screen = ann.screen();
    assert_eq!(screen.total(item("diamond")), 40, "{screen:?}");
    assert_eq!(screen.total(item("emerald")), 7, "{screen:?}");
    // Each of the plugin's calls was accepted.
    let failed = common::logs::lines()
        .into_iter()
        .filter(|l| l.contains("edit failed"))
        .collect::<Vec<_>>();
    assert_eq!(failed, Vec::<String>::new());
    instance.shutdown().await;
}
