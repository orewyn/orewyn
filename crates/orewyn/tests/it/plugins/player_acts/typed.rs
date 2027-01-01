//! Text that a player types for another plugin, in an anvil, a dialog or a sign editor, while
//! a moderator checks it (issue #3524): the plugin that asked hears only what passed.

use orewyn::instance::Instance;
use orewyn::protocol::{Identifier, LengthPrefixed, Nbt, OptionalNbt};
use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::protocol::generated::play::serverbound::CustomClickAction;

use super::{CHECKED, start_plugins, told, world};
use crate::common::inventory::Player;
use crate::common::plugins::{self, Dir};
use crate::common::worlds::{join, next_seen};
use crate::common::{clients, logs};

const UNCHECKED: &str = "Your text could not be checked, so it was not used. Try again soon";

/// The moderator and the plugin `asker` of the package `package`.
fn moderated(package: &str, asker: &str) -> Dir {
    let packages = plugins::packages_of(&["orewyn_test_acts", package]);
    let off = super::ALL.iter().filter(|id| **id != CHECKED);
    let packages = off.fold(packages, |d, id| d.toggle(id, false));
    if package == "orewyn_test_clients" {
        clients::only_in(packages, asker)
    } else {
        packages
    }
}

async fn ann_on(package: &str, asker: &str) -> (Instance, Player, Dir) {
    logs::capture();
    let dir = moderated(package, asker);
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let ann = Player::new(join(&instance, "Ann").await.0);
    (instance, ann, dir)
}

/// What Ann is told next, which is `count` lines.
async fn next(ann: &mut Player, count: usize) -> Vec<String> {
    told(ann, |_, said| said.len() >= count).await
}

#[tokio::test]
async fn an_anvil_text_that_is_refused_never_reaches_its_plugin() {
    let (instance, mut ann, _dir) = ann_on("orewyn_test_clients", "test:anvil").await;
    // The anvil takes text once it holds the item of the menu.
    while !matches!(next_seen(&mut ann.client).await, Seen::MenuItems(_)) {}
    ann.client.type_in_menu("bad").await.unwrap();
    assert_eq!(next(&mut ann, 1).await, ["refused Menu(1)"]);
    ann.client.type_in_menu("Bob").await.unwrap();
    assert_eq!(next(&mut ann, 1).await, ["typed 1 Bob"]);
    // A moderator that fails refuses the text as well, and Ann hears why.
    ann.client.type_in_menu("crash").await.unwrap();
    assert_eq!(next(&mut ann, 2).await, [UNCHECKED, "refused Menu(1)"]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dialog_answer_that_is_refused_never_reaches_its_plugin() {
    let (instance, mut ann, _dir) = ann_on("orewyn_test_clients", "test:form").await;
    // What the plugin shows as Ann enters comes first, the form last.
    while !matches!(next_seen(&mut ann.client).await, Seen::Dialog(d) if d.title == "Join") {}
    ann.client
        .click_dialog(0, &[("nick", "bad")])
        .await
        .unwrap();
    assert_eq!(next(&mut ann, 1).await, ["refused Dialog(1)"]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_sign_editor_answer_that_is_refused_never_reaches_its_plugin() {
    let (instance, mut ann, _dir) = ann_on("orewyn_test_screens", "test:screens").await;
    for (typed, said) in [
        ("bad", vec!["refused Sign(3)"]),
        ("crash", vec![UNCHECKED, "refused Sign(3)"]),
        ("good", vec!["sign 3: good|||"]),
    ] {
        let editors = ann.editors.len();
        ann.client.command("screens sign").await.unwrap();
        ann.until(|p| p.editors.len() > editors).await;
        let lines = [typed, "", "", ""].map(str::to_owned);
        ann.client.type_sign(&lines).await.unwrap();
        assert_eq!(next(&mut ann, said.len()).await, said);
    }
    instance.shutdown().await;
}

/// A `custom` click of a data pack's dialog with `word` in it, as any client can send.
pub(super) fn custom(word: &str) -> CustomClickAction {
    CustomClickAction {
        id: Identifier::new("acme:own").unwrap(),
        payload: LengthPrefixed(OptionalNbt(Some(Nbt::String(word.into())))),
    }
}

#[tokio::test]
async fn a_custom_click_that_is_refused_never_reaches_its_plugin() {
    let (instance, mut ann, _dir) = ann_on("orewyn_test_clients", "test:commands").await;
    let heard = |word: &str| format!("custom acme:own Some(\"\\\"{word}\\\"\") None");
    // The refused one is first, so that the next line shows that nothing came of it.
    ann.client.send_packet(&custom("bad")).await.unwrap();
    ann.client.send_packet(&custom("good")).await.unwrap();
    assert_eq!(next(&mut ann, 1).await, [heard("good")]);
    // A moderator that fails refuses the click as well, and Ann hears why.
    ann.client.send_packet(&custom("crash")).await.unwrap();
    assert_eq!(next(&mut ann, 1).await, [UNCHECKED]);
    // The next click is a call of its own.
    ann.client.send_packet(&custom("fine")).await.unwrap();
    assert_eq!(next(&mut ann, 1).await, [heard("fine")]);
    instance.shutdown().await;
}
