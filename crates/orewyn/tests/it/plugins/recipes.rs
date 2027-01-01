//! `host:recipes`: a plugin adds recipes and removes a vanilla one, and a client sees it at the
//! grid and the stations.

use crate::common;
use crate::common::clock::hurry;
use crate::common::recipes;
use crate::common::scene;

use common::building::{item, joined, state_of};
use common::inventory::{Player, some};
use common::plugins;
use common::reload::{self, Running};
use common::worlds::seen_until;
use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

pub(super) const EDITOR: &str = "test:recipes";

/// A flat world with its floor at y 62, so that stations can stand beside a player.
pub(super) const WORLD: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
    game-mode = \"survival\"\ngenerator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n";

/// A player at `x`, with these items in the hotbar, in order.
pub(super) async fn player(running: &Running, name: &str, x: i32, items: &[&str]) -> Player {
    let mut player = Player::new(joined(&running.instance, name).await);
    scene::teleport(&running.instance, name, [f64::from(x) + 0.5, 63.0, 0.5]);
    let moved = |s: &Seen| matches!(s, Seen::Teleport { .. });
    let got = seen_until(&mut player.client, |_, got| got.iter().any(moved)).await;
    player.take(got);
    for (slot, item) in items.iter().enumerate() {
        scene::stack(&running.instance, name, item);
        player.until(|p| p.own.at(36 + slot).is_some()).await;
    }
    player
}

/// What the player's own grid makes of the stack in the hotbar slot `from`.
pub(super) async fn crafted(player: &mut Player, from: i16) {
    player.pick(36 + from).await;
    player.pick(1).await;
    player.synced().await;
}

/// The stack goes back to where it came from.
pub(super) async fn put_back(player: &mut Player, from: i16) {
    player.pick(1).await;
    player.pick(36 + from).await;
    player.synced().await;
}

/// Opens a station of this block beside the player, and shift clicks the hotbar slots into it.
pub(super) async fn station(
    running: &Running,
    player: &mut Player,
    x: i32,
    block: &str,
    inputs: &[i16],
) {
    if player.open.is_some() {
        player.close().await;
    }
    scene::block(
        &running.instance,
        [x + 1, 63, 0],
        &format!("minecraft:{block}"),
    );
    let want = state_of(block);
    let there = |p: &Player| p.client.block_at(x + 1, 63, 0) == want;
    player.until(there).await;
    player.client.select_slot(8).await.unwrap();
    player.use_on([x + 1, 63, 0]).await;
    player.until(|p| p.open.is_some()).await;
    for from in inputs {
        let window = player.window();
        // The hotbar comes last among the slots of a screen.
        let slots = i16::try_from(player.screen().size).unwrap();
        player
            .click_shown(window, slots - 9 + from, 0, ContainerInput::QuickMove)
            .await;
    }
}

const ITEMS: [&str; 4] = ["oak_log", "dirt 8", "wooden_sword", "stick"];

#[tokio::test]
async fn a_plugin_adds_and_removes_recipes_and_its_removal_undoes_them() {
    hurry();
    common::logs::capture();
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_recipes",
    ]));
    let (_world, world) = recipes::given(WORLD);
    let extra = format!("keep-alive-interval-ms = 100\n{}{world}", reload::FAST);
    let mut running = reload::start(dir, &extra).await;

    let mut ann = player(&running, "Ann", 0, &ITEMS).await;
    // The removed recipe makes nothing.
    crafted(&mut ann, 0).await;
    ann.stays(500, |p| p.own.at(0).is_none()).await;
    put_back(&mut ann, 0).await;
    // The added one makes a named stack.
    crafted(&mut ann, 1).await;
    ann.until(|p| p.own.at(0).is_some()).await;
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
    ann.until_shows(&[(1, some("emerald", 1))]).await;
    assert_eq!(ann.screen().at(1), some("emerald", 1), "{:?}", ann.screen());

    // The dirt is the template, the sword the base and the stick the addition.
    station(&running, &mut ann, 0, "smithing_table", &[1, 2, 3]).await;
    ann.until_shows(&[(3, some("golden_sword", 1))]).await;
    assert_eq!(
        ann.screen().at(3),
        some("golden_sword", 1),
        "{:?}",
        ann.screen()
    );

    station(&running, &mut ann, 0, "furnace", &[]).await;
    ann.close().await;
    scene::give(&running.instance, "Ann", "coal", 1);
    let coal = item("coal");
    ann.until(|p| p.own.slots.iter().any(|(_, s)| s.item == coal))
        .await;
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
    bob.until(|p| p.own.at(0).is_some()).await;
    assert_eq!(bob.own.at(0), some("oak_planks", 4), "{:?}", bob.own);
    put_back(&mut bob, 0).await;
    crafted(&mut bob, 1).await;
    bob.stays(500, |p| p.own.at(0).is_none()).await;
    running.shutdown().await;
}
