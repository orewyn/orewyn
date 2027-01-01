//! One `#[orewyn::moderate]` handler and every kind of typed text (issue #3526): the same bad
//! word while the handler answers and while it traps. The anvil's name is with its tests, in
//! `claimed_blocks/stations/names.rs`.

use orewyn::instance::Instance;
use orewyn::tools::testclient::Seen;

use super::creative_text::{named, put};
use super::items::write;
use super::typed::custom;
use super::{answered, first_line, start_plugins, told, type_on, world};
use crate::common::building::{HOTBAR, joined};
use crate::common::inventory::{Player, some};
use crate::common::plugins::{self, Dir};
use crate::common::worlds::{join, next_seen};
use crate::common::{clients, logs, scene};
use crate::signs::{GROUND, SIGN};

const UNCHECKED: &str = "Your text could not be checked, so it was not used. Try again soon";
const NOT_ALLOWED: &str = "Your text was not allowed";

/// Ann on an instance, with what she is sent as she enters still to be read.
async fn arriving(dir: Dir) -> (Instance, Player, Dir) {
    logs::capture();
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let ann = Player::new(join(&instance, "Ann").await.0);
    (instance, ann, dir)
}

async fn ann_on(dir: Dir, mode: &str) -> (Instance, Player, Dir) {
    logs::capture();
    let instance = start_plugins(&dir, &world(mode, 0.5, None)).await;
    let ann = Player::new(joined(&instance, "Ann").await);
    (instance, ann, dir)
}

fn moderator() -> Dir {
    scene::add(plugins::package_of("orewyn_test_moderated"))
}

/// The moderator and the plugin `asker`, which asks Ann for a text.
fn with_asker(package: &str, asker: &str) -> Dir {
    let packages = plugins::packages_of(&["orewyn_test_moderated", package]);
    if package == "orewyn_test_clients" {
        clients::only_in(packages, asker).toggle("test:moderated", true)
    } else {
        packages
    }
}

/// Ann is told these lines, in any order.
async fn hears(ann: &mut Player, lines: &[&str]) {
    let mut got = told(ann, |_, said| said.len() >= lines.len()).await;
    let mut lines = lines.to_vec();
    got.sort();
    lines.sort_unstable();
    assert_eq!(got, lines);
}

#[tokio::test]
async fn chat_and_commands_are_moderated() {
    let (instance, mut ann, _dir) = ann_on(moderator(), "survival").await;
    ann.client.say("bad").await.unwrap();
    hears(&mut ann, &["No Chat"]).await;
    ann.client.say("crash").await.unwrap();
    hears(&mut ann, &[UNCHECKED]).await;
    ann.client.say("meh").await.unwrap();
    hears(&mut ann, &["<Ann> ***"]).await;
    ann.client.command("bad").await.unwrap();
    hears(&mut ann, &["No Command"]).await;
    ann.client.command("crash").await.unwrap();
    hears(&mut ann, &[UNCHECKED]).await;
    // A command cannot be replaced, so a handler that tries refuses it.
    ann.client.command("meh").await.unwrap();
    hears(&mut ann, &[NOT_ALLOWED]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn signs_and_books_are_moderated() {
    let (instance, mut ann, _dir) = ann_on(moderator(), "survival").await;
    scene::give(&instance, "Ann", "oak_sign", 1);
    ann.until(|p| p.own.at(36) == some("oak_sign", 1)).await;
    let mut click = GROUND;
    for (text, said, line) in [
        ("bad", "No Sign", ""),
        ("crash", UNCHECKED, ""),
        ("meh", "", "***"),
    ] {
        let editors = ann.editors.len();
        ann.use_on(click).await;
        // The first click places the sign; a later one with the empty hand opens it again.
        click = SIGN;
        ann.until(|p| p.editors.len() > editors).await;
        type_on(&mut ann, SIGN, true, text).await;
        if said.is_empty() {
            ann.until(|p| first_line(p).as_deref() == Some(line)).await;
        } else {
            hears(&mut ann, &[said]).await;
            assert_eq!(first_line(&ann).unwrap_or_default(), line);
        }
    }

    scene::give(&instance, "Ann", "writable_book", 1);
    ann.until(|p| p.own.at(36) == some("writable_book", 1))
        .await;
    for (title, said) in [("bad", "No Book"), ("crash", UNCHECKED)] {
        write(&mut ann, Some(title)).await;
        hears(&mut ann, &[said]).await;
        ann.until(|p| p.own.size > 0).await;
        assert_eq!(ann.own.at(36), some("writable_book", 1));
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn the_texts_of_a_creative_item_are_moderated() {
    let (instance, mut ann, _dir) = ann_on(moderator(), "creative").await;
    answered(&mut ann).await;
    // `meh` would be a replacement, which an item cannot take.
    for (name, said) in [
        ("bad", "No CreativeItem"),
        ("crash", UNCHECKED),
        ("meh", NOT_ALLOWED),
    ] {
        put(&mut ann, HOTBAR, "stick", named(name)).await;
        hears(&mut ann, &[said]).await;
        ann.until(|p| p.own.size > 0).await;
        assert_eq!(ann.own.at(36), None);
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn the_text_of_a_menu_field_is_moderated() {
    let dir = with_asker("orewyn_test_clients", "test:anvil");
    let (instance, mut ann, _dir) = arriving(dir).await;
    // The anvil takes text once it holds the item of the menu.
    while !matches!(next_seen(&mut ann.client).await, Seen::MenuItems(_)) {}
    ann.client.type_in_menu("bad").await.unwrap();
    hears(&mut ann, &["No MenuField", "refused Menu(1)"]).await;
    ann.client.type_in_menu("crash").await.unwrap();
    hears(&mut ann, &[UNCHECKED, "refused Menu(1)"]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dialog_answer_is_moderated() {
    for (typed, said) in [("bad", "No Dialog"), ("crash", UNCHECKED)] {
        let dir = with_asker("orewyn_test_clients", "test:form");
        let (instance, mut ann, _dir) = arriving(dir).await;
        // What the plugin shows as Ann enters comes first, the form last.
        while !matches!(next_seen(&mut ann.client).await, Seen::Dialog(d) if d.title == "Join") {}
        ann.client
            .click_dialog(0, &[("nick", typed)])
            .await
            .unwrap();
        hears(&mut ann, &[said, "refused Dialog(1)"]).await;
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_sign_editor_answer_is_moderated() {
    let dir = with_asker("orewyn_test_screens", "test:screens");
    let (instance, mut ann, _dir) = ann_on(dir, "survival").await;
    for (typed, said) in [("bad", "No SignEditor"), ("crash", UNCHECKED)] {
        let editors = ann.editors.len();
        // The command has no free text, so the moderator lets it run.
        ann.client.command("screens sign").await.unwrap();
        ann.until(|p| p.editors.len() > editors).await;
        let lines = [typed, "", "", ""].map(str::to_owned);
        ann.client.type_sign(&lines).await.unwrap();
        hears(&mut ann, &[said, "refused Sign(3)"]).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn the_payload_of_a_custom_click_is_moderated() {
    let dir = with_asker("orewyn_test_clients", "test:commands");
    let (instance, mut ann, _dir) = ann_on(dir, "survival").await;
    for (typed, said) in [("bad", "No CustomClick"), ("crash", UNCHECKED)] {
        ann.client.send_packet(&custom(typed)).await.unwrap();
        hears(&mut ann, &[said]).await;
    }
    ann.client.send_packet(&custom("good")).await.unwrap();
    hears(&mut ann, &["custom acme:own Some(\"\\\"good\\\"\") None"]).await;
    instance.shutdown().await;
}
