//! `host:recipes`: a plugin adds recipes and removes a vanilla one, and a client sees it at the
//! grid and the stations.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{item, joined};
use common::inventory::{Player, some};
use common::plugins;
use common::reload::{self, Running};
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

const EDITOR: &str = "test:recipes";

/// A world with chunks, so that blocks can be set.
const WORLD: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
    game-mode = \"survival\"\ngenerator = \"vanilla:overworld\"\nspawn = [0.5, 201.0, 0.5]\n";

/// A player high above the spawn, on one block, so that stations can stand beside them.
async fn player(running: &Running, name: &str, x: i32, items: &[&str]) -> Player {
    let mut player = Player::new(joined(&running.instance, name).await);
    // The chunks come with the player, and a block is set only in one that is loaded.
    for command in [
        format!("tp {name} {x}.5 201 0.5"),
        format!("setblock {x} 200 0 minecraft:stone"),
    ] {
        running.instance.command(&command);
        player.wait(500).await;
    }
    for item in items {
        running.instance.command(&format!("give {name} {item}"));
        player.wait(300).await;
    }
    player
}

/// What the player's own grid makes of the stack in the hotbar slot `from`.
async fn crafted(player: &mut Player, from: i16) {
    player.pick(36 + from).await;
    player.pick(1).await;
    player.wait(500).await;
}

/// The stack goes back to where it came from.
async fn put_back(player: &mut Player, from: i16) {
    player.pick(1).await;
    player.pick(36 + from).await;
    player.wait(300).await;
}

/// Opens a station of this block beside the player, and shift clicks the hotbar slots into it.
async fn station(running: &Running, player: &mut Player, x: i32, block: &str, inputs: &[i16]) {
    if player.open.is_some() {
        player.close().await;
    }
    running
        .instance
        .command(&format!("setblock {} 201 0 minecraft:{block}", x + 1));
    player.wait(500).await;
    player.client.select_slot(8).await.unwrap();
    player.use_on([x + 1, 201, 0]).await;
    for from in inputs {
        let window = player.window();
        // The hotbar comes last among the slots of a screen.
        let slots = i16::try_from(player.screen().size).unwrap();
        player
            .click(window, slots - 9 + from, 0, ContainerInput::QuickMove)
            .await;
        player.wait(400).await;
    }
}

const ITEMS: [&str; 4] = ["oak_log", "dirt 8", "wooden_sword", "stick"];

#[tokio::test]
async fn a_plugin_adds_and_removes_recipes_and_its_removal_undoes_them() {
    common::logs::capture();
    let dir = plugins::package_of("orewyn_test_recipes");
    let extra = format!("keep-alive-interval-ms = 100\n{}{WORLD}", reload::FAST);
    let mut running = reload::start(dir, &extra).await;

    let mut ann = player(&running, "Ann", 0, &ITEMS).await;
    // The removed recipe makes nothing.
    crafted(&mut ann, 0).await;
    assert_eq!(ann.own.at(0), None, "{:?}", ann.own);
    put_back(&mut ann, 0).await;
    // The added one makes a named stack.
    crafted(&mut ann, 1).await;
    assert_eq!(ann.own.at(0), some("diamond", 2), "{:?}", ann.own);
    let named = ann.own.components.iter().find(|c| c.0 == 0);
    assert!(
        named.is_some_and(|c| c.1.contains("Prize")),
        "{:?}",
        ann.own
    );
    put_back(&mut ann, 1).await;

    station(&running, &mut ann, 0, "stonecutter", &[1]).await;
    let window = ann.window();
    ann.client.click_button(window, 0).await.unwrap();
    ann.wait(500).await;
    assert_eq!(ann.screen().at(1), some("emerald", 1), "{:?}", ann.screen());

    // The dirt is the template, the sword the base and the stick the addition.
    station(&running, &mut ann, 0, "smithing_table", &[1, 2, 3]).await;
    assert_eq!(
        ann.screen().at(3),
        some("golden_sword", 1),
        "{:?}",
        ann.screen()
    );

    station(&running, &mut ann, 0, "furnace", &[]).await;
    ann.close().await;
    running.instance.command("give Ann coal");
    ann.wait(500).await;
    // The shift clicks above gave everything back: dirt to slot 1, coal to the first free one.
    station(&running, &mut ann, 0, "furnace", &[1, 4]).await;
    ann.until(|p| p.screen().at(2).is_some()).await;
    assert_eq!(ann.screen().at(2).unwrap().item, item("gold_ingot"));
    ann.close().await;

    // Turned off, the edits go.
    let from = common::logs::lines().len();
    running.dir.toggles.push((EDITOR.to_owned(), false));
    running.save_config();
    assert!(running.reload_applied(from, EDITOR).await);
    let mut bob = player(&running, "Bob", 8, &ITEMS).await;
    crafted(&mut bob, 0).await;
    assert_eq!(bob.own.at(0), some("oak_planks", 4), "{:?}", bob.own);
    put_back(&mut bob, 0).await;
    crafted(&mut bob, 1).await;
    assert_eq!(bob.own.at(0), None, "{:?}", bob.own);
    running.shutdown().await;
}
