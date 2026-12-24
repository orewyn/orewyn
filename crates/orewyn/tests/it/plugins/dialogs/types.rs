//! `host:dialogs`: every type of dialog, its body, the actions of its buttons
//! and its settings, as a client is shown them.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::clients::{SCOPES, only};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, seen};
use orewyn::tools::testclient::{Seen, ShownDialog, TestClient};

async fn next(client: &mut TestClient) -> Seen {
    client
        .next_seen(Duration::from_secs(2))
        .await
        .unwrap()
        .unwrap()
}

async fn shown(client: &mut TestClient) -> ShownDialog {
    match next(client).await {
        Seen::Dialog(dialog) => dialog,
        other => panic!("no dialog but {other:?}"),
    }
}

/// Presses a button and takes what the plugin says about the answer.
async fn answer(client: &mut TestClient, button: usize, said: &str) {
    client.click_dialog(button, &[]).await.unwrap();
    assert_eq!(next(client).await, Seen::Message(said.into()));
}

fn strings(all: &[&str]) -> Vec<String> {
    all.iter().map(|s| (*s).to_owned()).collect()
}

#[tokio::test]
async fn a_plugin_shows_every_type_of_dialog() {
    let instance = plugins::start(&only("test:screens", SCOPES[0]), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;

    let notice = shown(&mut ann).await;
    assert_eq!(notice.kind, "notice");
    assert_eq!(notice.body, ["minecraft:bread x8 Lunch"]);
    let note = ("note".into(), "minecraft:text multiline 3 60".into());
    assert_eq!(notice.inputs, [note]);
    assert_eq!(notice.actions, ["answer"]);
    // Too many lines: dropped, and the dialog stays.
    ann.click_dialog(0, &[("note", "a\nb\nc\nd")])
        .await
        .unwrap();
    assert_eq!(seen(&mut ann, 500).await, []);
    ann.click_dialog(0, &[("note", "a\nb")]).await.unwrap();
    assert_eq!(next(&mut ann).await, Seen::Message("answer 1 0 a/b".into()));

    let confirmation = shown(&mut ann).await;
    assert_eq!(confirmation.kind, "confirmation");
    assert_eq!(confirmation.buttons, ["Open", "No"]);
    let open = "open_url https://example.org/rules";
    assert_eq!(confirmation.actions, [open, "answer"]);
    answer(&mut ann, 1, "answer 2 1 -").await;

    let actions = shown(&mut ann).await;
    assert_eq!(actions.settings, "no-escape after=wait_for_response");
    assert_eq!(
        actions.actions,
        strings(&[
            "copy_to_clipboard orewyn.example",
            "suggest_command /help",
            "run_command help",
            "dynamic/run_command warp $(place)",
            "show_dialog",
            "answer",
            "nothing",
        ])
    );
    assert_eq!(actions.dialogs[0].title, "More");
    // It waits for the next dialog, and answers again meanwhile.
    ann.click_dialog(4, &[]).await.unwrap();
    answer(&mut ann, 0, "answer 7 0 -").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dialog_list_that_stays_open_answers_again_and_its_entries_answer() {
    let instance = plugins::start(&only("test:screens", SCOPES[0]), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    shown(&mut ann).await;
    answer(&mut ann, 0, "answer 1 0 ").await;
    shown(&mut ann).await;
    answer(&mut ann, 1, "answer 2 1 -").await;
    shown(&mut ann).await;
    answer(&mut ann, 5, "answer 3 5 -").await;

    let list = shown(&mut ann).await;
    assert_eq!(list.kind, "dialog_list");
    assert_eq!(list.settings, "no-pause after=none");
    let entries: Vec<&str> = list.dialogs.iter().map(|d| &*d.external_title).collect();
    assert_eq!(entries, ["Archer", "Miner"]);
    assert_eq!(list.buttons, ["Leave"]);
    // It stays open, so it answers more than once.
    answer(&mut ann, 0, "answer 4 0 -").await;
    answer(&mut ann, 0, "answer 4 0 -").await;

    ann.open_listed_dialog(1).unwrap();
    answer(&mut ann, 0, "answer 9 0 -").await;
    let links = shown(&mut ann).await;
    assert_eq!(links.kind, "server_links");
    assert_eq!(links.buttons, ["Bye"]);
    instance.shutdown().await;
}
