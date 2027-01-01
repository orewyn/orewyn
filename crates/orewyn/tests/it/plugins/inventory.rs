//! `host:inventory`: a plugin gives a kit, reads it back, takes from it and clears it, fills a
//! chest, and edits during clicks without duplicating an item.

use crate::common;
use crate::common::scene;

use common::building::{item, joined, start_plugins, state_of};
use common::clock;
use common::inventory::{Player, some};
use common::plugins::{self, Dir};
use common::worlds::{join, none_in};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::{Seen, TestClient};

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
    let dir = scene::add(plugins::package_of("orewyn_test_inventory"))
        .toggle(plugin, true)
        .toggle(other, false);
    let instance = start_plugins(&dir, WORLD).await;
    (instance, dir)
}

/// Says a word to the plugin.
async fn tell(ann: &mut Player, word: &str) {
    ann.client.say(word).await.unwrap();
}

/// Says a word to the plugin and returns the messages that answer it.
async fn heard(ann: &mut Player, word: &str) -> Vec<String> {
    tell(ann, word).await;
    let answers = |m: &String| !m.starts_with('<');
    let mut told = ann.until_said(|_, said| said.iter().any(answers)).await;
    told.retain(answers);
    told
}

/// What [`heard`] returns, as one text.
async fn say(ann: &mut Player, word: &str) -> String {
    heard(ann, word).await.join("\n")
}

/// Waits until the client shows the chest, which it has to before it can use it.
async fn until_chest(ann: &mut Player) {
    let [x, y, z] = CHEST;
    let chest = state_of("chest");
    ann.until(|p| p.client.block_at(x, y, z) == chest).await;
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
        matches!(&*answer, [only] if only.starts_with("chat.type.advancement.task(Ann,")),
        "{answer:?}"
    );
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let more = |s: &Seen| matches!(s, Seen::Message(m) if !m.starts_with('<'));
    let got = none_in(&mut ann.client, 500, read, more).await;
    ann.take(got);
    // The client sees it: the helmet worn, the items in the hotbar.
    ann.until(|p| p.own.at(5).is_some() && p.own.at(37).is_some())
        .await;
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

    tell(&mut ann, "take").await;
    ann.until(|p| p.own.at(36) == some("bread", 6)).await;
    assert_eq!(ann.own.at(36), some("bread", 6));

    tell(&mut ann, "strip").await;
    ann.until(|p| p.own.slots.is_empty()).await;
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
    // With its chunks, so that the chest has where to stand.
    let client = joined(&instance, "Ann").await;
    let mut ann = Player::new(client);
    let none = say(&mut ann, "look").await;
    assert!(none.contains("no container"), "{none}");

    scene::block(&instance, [2, 63, 0], "chest");
    until_chest(&mut ann).await;
    ann.use_on(CHEST).await;
    tell(&mut ann, "fill").await;
    let filled = [(0, some("diamond", 5)), (26, some("stone", 64))];
    ann.until_shows(&filled).await;
    assert_eq!(ann.screen().at(0), some("diamond", 5));
    assert_eq!(ann.screen().at(26), some("stone", 64));
    assert_eq!(
        say(&mut ann, "look").await,
        "27: 0 minecraft:diamond 5 Gem; 26 minecraft:stone 64 "
    );
    tell(&mut ann, "empty").await;
    ann.until_shows(&[(0, None), (26, None)]).await;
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
    // With its chunks, so that the chest has where to stand.
    let client = joined(&instance, "Ann").await;
    let mut ann = Player::new(client);
    ann.wait(300).await;
    scene::block(&instance, [2, 63, 0], "chest");
    scene::give(&instance, "Ann", "diamond", 40);
    scene::give(&instance, "Ann", "emerald", 7);
    until_chest(&mut ann).await;
    ann.until(|p| p.own.total(item("diamond")) == 40 && p.own.total(item("emerald")) == 7)
        .await;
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
            // By ticks: a slow tick would else gather more clicks than the plugin may edit.
            clock::ticks_pass(&instance, 1).await;
        }
    }
    ann.wait(500).await;
    ann.close().await;
    ann.use_on(CHEST).await;
    ann.until(|p| p.open.is_some()).await;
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
