//! A menu with slots that the player may fill and empty (`test:station`).

use crate::common;
use crate::common::scene;

use common::building::{joined, start_plugins, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;
use common::worlds::{join, nothing_for};
use orewyn::instance::Instance;
use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

/// The hotbar's first slot below a menu of one row.
const HOTBAR: i16 = 36;

/// An instance with `test:station`, and Ann with five stone and the menu open.
async fn ann_at_the_menu(world: &str) -> (Instance, Player, plugins::Dir) {
    common::logs::capture();
    let dir = scene::add(only("test:station"));
    let instance = start_plugins(&dir, world).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    scene::give(&instance, "Ann", "stone", 5);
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
        self.click_shown(window, slot, 0, ContainerInput::Pickup)
            .await
    }

    async fn shift(&mut self, slot: i16) -> Vec<String> {
        let window = self.window();
        self.click_shown(window, slot, 0, ContainerInput::QuickMove)
            .await
    }

    /// Clicks the button that reads the open slots, and returns what the plugin says.
    async fn read_slots(&mut self) -> Vec<String> {
        let mut said = self.left(0).await;
        if said.is_empty() {
            said = self.until_said(|_, said| !said.is_empty()).await;
        }
        said
    }
}

/// How many items Ann's own window holds below the crafting grid.
fn back(ann: &Player) -> i32 {
    (9..45).filter_map(|i| ann.own.at(i)).map(|s| s.count).sum()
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
    assert_eq!(ann.read_slots().await, ["held [3=5]"]);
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
    // The plugin opens the menu again for that button: its answer comes after that.
    assert_eq!(ann.read_slots().await, ["held []"]);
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
    ann.click_shown(window, 1, 0, ContainerInput::Swap).await;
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
    // What the window held before the menu says nothing about what comes back.
    ann.own.slots.clear();
    ann.client.close_window(ann.window()).await.unwrap();
    let said = ann
        .until_said(|p, said| !said.is_empty() && back(p) == 5)
        .await;
    assert_eq!(said, ["closed"]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_that_changes_or_closes_the_menu_gives_the_items_back() {
    let (instance, mut ann, _dir) = ann_at_the_menu(&flat()).await;
    // Three stone into slot 3 and two into slot 4.
    ann.left(HOTBAR).await;
    let window = ann.window();
    ann.click_shown(window, 4, 1, ContainerInput::Pickup).await;
    ann.click_shown(window, 4, 1, ContainerInput::Pickup).await;
    ann.left(3).await;
    assert_eq!(ann.read_slots().await, ["held [3=3 4=2]"]);
    // Slot 4 is no longer open: its stone goes back, that of slot 3 stays.
    ann.left(8).await;
    ann.until(|p| p.screen().at(4).is_none()).await;
    assert_eq!(ann.read_slots().await, ["held [3=3]"]);
    assert_eq!(ann.screen().at(4), None);
    assert_eq!(stone(&ann), 5);
    // The plugin's own close raises no `menu-closed`.
    ann.own.slots.clear();
    let window = ann.window();
    ann.click(window, 7, 0, ContainerInput::Pickup).await;
    let said = ann.until_said(|p, _| back(p) == 5).await;
    assert_eq!(said, Vec::<String>::new());
    nothing_for(&mut ann.client, 600, |s| matches!(s, Seen::Message(_))).await;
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

    let instance = start_plugins(&dir, &world).await;
    // The inventory comes with the chunks, which `joined` reads past.
    let mut ann = Player::new(join(&instance, "Ann").await.0);
    ann.until(|p| (9..45).any(|i| p.own.at(i) == some("stone", 5)))
        .await;
    instance.shutdown().await;
}
