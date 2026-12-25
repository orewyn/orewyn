//! A menu with slots that the player may fill and empty (`test:station`).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{joined, providers, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;
use common::worlds::join;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

/// The hotbar's first slot below a menu of one row.
const HOTBAR: i16 = 36;

async fn start(dir: &plugins::Dir, world: &str) -> Instance {
    let config = plugins::config(dir, world);
    Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts")
}

/// An instance with `test:station`, and Ann with five stone and the menu open.
async fn ann_at_the_menu(world: &str) -> (Instance, Player, plugins::Dir) {
    common::logs::capture();
    let dir = only("test:station", "");
    let instance = start(&dir, world).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("give Ann stone 5");
    ann.until(|p| p.own.at(HOTBAR.unsigned_abs().into()) == some("stone", 5))
        .await;
    ann.client.select_slot(4).await.unwrap();
    ann.until(|p| p.open.is_some()).await;
    ann.until(|p| p.screen().at(HOTBAR.unsigned_abs().into()) == some("stone", 5))
        .await;
    (instance, ann, dir)
}

fn flat() -> String {
    world("survival", 0.5, None)
}

impl Player {
    async fn left(&mut self, slot: i16) -> Vec<String> {
        let window = self.window();
        self.click(window, slot, 0, ContainerInput::Pickup).await;
        self.wait(400).await
    }

    async fn shift(&mut self, slot: i16) -> Vec<String> {
        let window = self.window();
        self.click(window, slot, 0, ContainerInput::QuickMove).await;
        self.wait(400).await
    }
}

/// How much stone Ann has in the own slots below the menu and in its slots 3 and 4.
fn stone(ann: &Player) -> i32 {
    let screen = ann.screen();
    let slots = [3, 4].into_iter().chain(9..45);
    let held = slots.filter_map(|i| screen.at(i));
    held.chain(screen.cursor).map(|s| s.count).sum()
}

#[tokio::test]
async fn a_player_fills_an_open_slot_that_the_plugin_reads() {
    let (instance, mut ann, _dir) = ann_at_the_menu(&flat()).await;
    ann.left(HOTBAR).await;
    ann.left(3).await;
    assert_eq!(ann.screen().at(3), some("stone", 5));
    assert_eq!(ann.left(0).await, ["held [3=5]"]);
    // The button stayed where it is, and nothing was made or lost.
    assert_eq!(ann.screen().at(0).map(|s| s.count), Some(1));
    assert_eq!(stone(&ann), 5);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_locked_slot_takes_and_gives_nothing() {
    let (instance, mut ann, _dir) = ann_at_the_menu(&flat()).await;
    let button = ann.screen().at(7);
    // Nothing to take, with a click or a shift click.
    ann.left(8).await;
    let window = ann.window();
    ann.shift(0).await;
    assert_eq!(ann.screen().cursor, None);
    // A stack on the cursor stays there, on an empty locked slot and on a button.
    ann.left(HOTBAR).await;
    ann.left(1).await;
    ann.left(2).await;
    assert_eq!(ann.screen().cursor, some("stone", 5));
    assert_eq!(ann.screen().at(1), None);
    assert_eq!(ann.screen().at(7), button);
    // A number key moves nothing into a locked slot either.
    ann.left(HOTBAR).await;
    ann.click(window, 1, 0, ContainerInput::Swap).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(1), None);
    assert_eq!(
        ann.screen().at(HOTBAR.unsigned_abs().into()),
        some("stone", 5)
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn closing_the_screen_gives_the_items_back() {
    let (instance, mut ann, _dir) = ann_at_the_menu(&flat()).await;
    ann.shift(HOTBAR).await;
    assert_eq!(ann.screen().at(3), some("stone", 5));
    ann.client.close_window(ann.window()).await.unwrap();
    assert_eq!(ann.wait(600).await, ["closed"]);
    let back: i32 = (9..45).filter_map(|i| ann.own.at(i)).map(|s| s.count).sum();
    assert_eq!(back, 5);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_that_changes_or_closes_the_menu_gives_the_items_back() {
    let (instance, mut ann, _dir) = ann_at_the_menu(&flat()).await;
    // Three stone into slot 3 and two into slot 4.
    ann.left(HOTBAR).await;
    let window = ann.window();
    ann.click(window, 4, 1, ContainerInput::Pickup).await;
    ann.click(window, 4, 1, ContainerInput::Pickup).await;
    ann.left(3).await;
    assert_eq!(ann.left(0).await, ["held [3=3 4=2]"]);
    // Slot 4 is no longer open: its stone goes back, that of slot 3 stays.
    ann.left(8).await;
    assert_eq!(ann.left(0).await, ["held [3=3]"]);
    assert_eq!(ann.screen().at(4), None);
    assert_eq!(stone(&ann), 5);
    // The plugin's own close raises no `menu-closed`.
    assert_eq!(ann.left(7).await, Vec::<String>::new());
    let back: i32 = (9..45).filter_map(|i| ann.own.at(i)).map(|s| s.count).sum();
    assert_eq!(back, 5);
    instance.shutdown().await;
}

#[tokio::test]
async fn an_instance_that_stops_saves_what_lies_in_the_menu() {
    let saved = tempfile::tempdir().unwrap();
    let world = world("survival", 0.5, Some(&saved.path().join("world")));
    let (instance, mut ann, dir) = ann_at_the_menu(&world).await;
    ann.shift(HOTBAR).await;
    assert_eq!(ann.screen().at(3), some("stone", 5));
    instance.shutdown().await;

    let instance = start(&dir, &world).await;
    // The inventory comes with the chunks, which `joined` reads past.
    let mut ann = Player::new(join(&instance, "Ann").await.0);
    ann.until(|p| (9..45).any(|i| p.own.at(i) == some("stone", 5)))
        .await;
    instance.shutdown().await;
}
