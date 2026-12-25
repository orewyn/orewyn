//! `host:menus` and the operator level: a plugin opens, changes and closes a
//! menu, a click moves no item, and a plugin reads `ops.json` (milestone 0.0.12).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, seen};
use orewyn::tools::testclient::{Seen, ShownItem, TestClient};

fn opened() -> Seen {
    Seen::MenuOpened {
        rows: 2,
        title: "Shop".into(),
    }
}

/// The shop's items, with `bread` loaves. The IDs are of the item registry.
fn items(got: &Seen, bread: i32) {
    let Seen::MenuItems(items) = got else {
        panic!("no menu items in {got:?}");
    };
    let [a, b]: &[ShownItem; 2] = items.as_slice().try_into().unwrap();
    assert_eq!(
        (a.slot, a.count, a.name.as_deref(), a.lore.as_slice()),
        (4, bread, Some("[gold]Bread"), &["Fresh".to_owned()][..])
    );
    assert_eq!(
        (b.slot, b.count, b.name.as_deref(), b.item),
        (9, 1, None, 1)
    );
}

async fn next(client: &mut TestClient) -> Seen {
    client
        .next_seen(Duration::from_secs(2))
        .await
        .unwrap()
        .unwrap()
}

#[tokio::test]
async fn a_plugin_opens_changes_and_closes_a_menu() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:menu", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        assert_eq!(
            next(&mut ann).await,
            Seen::Message("no item `no_such_item`".into())
        );
        assert_eq!(next(&mut ann).await, opened());
        items(&next(&mut ann).await, 1);
        // A click moves nothing: the contents come again. The plugin hears it.
        ann.click_menu(4, 0).await.unwrap();
        items(&next(&mut ann).await, 1);
        assert_eq!(
            next(&mut ann).await,
            Seen::Message("click 1 4 0 false".into())
        );
        // The plugin changes the open menu: no new screen.
        items(&next(&mut ann).await, 2);
        assert_eq!(next(&mut ann).await, Seen::MenuClosed);
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_hears_the_player_close_a_menu() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:menu", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        next(&mut ann).await;
        assert_eq!(next(&mut ann).await, opened());
        items(&next(&mut ann).await, 1);
        ann.close_menu().await.unwrap();
        assert_eq!(next(&mut ann).await, Seen::Message("closed 1".into()));
        // The plugin stopped changing the menu that the player closed.
        assert_eq!(seen(&mut ann, 800).await, []);
        instance.shutdown().await;
    }
}

/// The registry IDs of the screens that `test:kinds` opens in turn, with their slots.
const KINDS: [(i32, usize); 16] = [
    (6, 9),
    (17, 5),
    (21, 27),
    (9, 3),
    (15, 3),
    (11, 3),
    (23, 3),
    (12, 5),
    (13, 10),
    (14, 2),
    (16, 3),
    (22, 4),
    (25, 2),
    (19, 4),
    (24, 3),
    (10, 1),
];

#[tokio::test]
async fn a_plugin_opens_every_vanilla_screen() {
    let instance = plugins::start(&only("test:kinds", ""), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    for (screen, slots) in KINDS {
        assert_eq!(
            next(&mut ann).await,
            Seen::MenuScreenOpened {
                screen,
                title: "Kind".into(),
            }
        );
        let got = next(&mut ann).await;
        let Seen::MenuItems(items) = &got else {
            panic!("no items in {got:?}");
        };
        // The last slot of the menu, not one of the player's own below it.
        assert_eq!(
            items.iter().map(|i| i.slot).collect::<Vec<_>>(),
            [slots - 1],
            "screen {screen}"
        );
        ann.click_menu(i16::try_from(slots - 1).unwrap(), 0)
            .await
            .unwrap();
        next(&mut ann).await;
    }
    instance.shutdown().await;
}

fn names(got: &Seen) -> Vec<(usize, String)> {
    let Seen::MenuItems(items) = got else {
        panic!("no menu items in {got:?}");
    };
    let name = |i: &ShownItem| (i.slot, i.name.clone().unwrap_or_default());
    items.iter().map(name).collect()
}

#[tokio::test]
async fn a_plugin_hears_what_is_typed_in_an_anvil() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:anvil", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        next(&mut ann).await;
        assert_eq!(names(&next(&mut ann).await), [(0, "Name".to_owned())]);
        ann.type_in_menu("Bob").await.unwrap();
        // The contents go again first, which takes away what the client made up.
        assert_eq!(names(&next(&mut ann).await), [(0, "Name".to_owned())]);
        assert_eq!(next(&mut ann).await, Seen::Message("typed 1 Bob".into()));
        assert_eq!(
            names(&next(&mut ann).await),
            [(0, "Name".to_owned()), (2, "Bob".to_owned())]
        );
        // Longer than vanilla's anvil takes: not heard.
        ann.type_in_menu(&"a".repeat(51)).await.unwrap();
        next(&mut ann).await;
        assert_eq!(seen(&mut ann, 500).await, []);
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_reads_the_operator_level_from_ops_json() {
    let ops = std::env::temp_dir().join(format!("orewyn-ops-{}.json", std::process::id()));
    let ann = orewyn::net::auth::offline_uuid("Ann");
    std::fs::write(
        &ops,
        format!(r#"[{{"uuid":"{ann}","name":"Ann","level":3}}]"#),
    )
    .unwrap();
    let toml = format!("ops-file = {:?}\n{TWO_WORLDS}", ops.display().to_string());
    for scope in SCOPES {
        let instance = plugins::start(&only("test:operator", scope), &toml).await;
        for (name, level) in [("Ann", 3), ("Bob", 0)] {
            let (mut client, _) = join(&instance, name).await;
            // Wait for the message itself: a busy machine can take over a second to join.
            assert_eq!(
                next(&mut client).await,
                Seen::Message(format!("operator level {level}"))
            );
            assert_eq!(seen(&mut client, 300).await, []);
        }
        instance.shutdown().await;
    }
    std::fs::remove_file(ops).unwrap();
}
