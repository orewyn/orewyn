//! `host:dialogs`: a plugin shows a form, the player presses a button and the
//! plugin reads what they typed; an answer to a dialog that was not shown is
//! dropped.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

mod types;

use crate::common;

use std::time::Duration;

use common::clients::{SCOPES, only};
use common::lists::{Lists, offline, run};
use common::plugins;
use common::worlds::{TWO_WORLDS, join, message, seen};
use orewyn::tools::testclient::{Seen, ShownDialog, TestClient};

async fn next(client: &mut TestClient) -> Seen {
    client
        .next_seen(Duration::from_secs(2))
        .await
        .unwrap()
        .unwrap()
}

fn input(key: &str, kind: &str) -> (String, String) {
    (key.to_owned(), format!("minecraft:{kind}"))
}

fn form() -> Seen {
    Seen::Dialog(ShownDialog {
        kind: "multi_action".into(),
        title: "Join".into(),
        body: vec!["Pick a team.".into()],
        inputs: vec![
            input("nick", "text"),
            input("team", "single_option"),
            input("ready", "boolean"),
            input("size", "number_range"),
        ],
        buttons: vec!["Play".into(), "Leave".into()],
        actions: vec!["answer".into(), "answer".into()],
        ..ShownDialog::default()
    })
}

/// The notice whose one button runs `command`.
fn run_button(command: &str) -> Seen {
    Seen::Dialog(ShownDialog {
        kind: "notice".into(),
        title: "x".into(),
        buttons: vec!["Go".into()],
        actions: vec![format!("run_command {command}")],
        ..ShownDialog::default()
    })
}

#[tokio::test]
async fn a_plugin_shows_a_form_and_reads_the_answer_once() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:form", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        assert_eq!(
            next(&mut ann).await,
            Seen::Message("a dialog needs a button".into())
        );
        // No permission of its own lets a button run a command.
        assert_eq!(next(&mut ann).await, run_button("help"));
        assert_eq!(
            next(&mut ann).await,
            Seen::Message("`say $(nobody)` names no input after `$(`".into())
        );
        assert_eq!(next(&mut ann).await, form());

        // Longer than the input takes: dropped, and the dialog stays.
        let typed = [("nick", "Annabelle Lee")];
        ann.click_dialog(0, &typed).await.unwrap();
        assert_eq!(seen(&mut ann, 500).await, []);

        let typed = [("nick", "Annie"), ("team", "blue"), ("ready", "true")];
        let click = ann.dialog_click(0, &typed).unwrap();
        ann.send_packet(&click).await.unwrap();
        assert_eq!(
            next(&mut ann).await,
            Seen::Message("answer 1 0 Annie blue true 1".into())
        );
        // The same click again answers nothing: the dialog is closed.
        ann.send_packet(&click).await.unwrap();
        assert_eq!(seen(&mut ann, 500).await, []);
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_closes_its_dialog_and_a_click_on_it_is_dropped() {
    let instance = plugins::start(&only("test:form", SCOPES[0]), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    for _ in 0..3 {
        next(&mut ann).await;
    }
    assert_eq!(next(&mut ann).await, form());
    ann.click_dialog(1, &[("size", "4")]).await.unwrap();
    assert_eq!(
        next(&mut ann).await,
        Seen::Message("answer 1 1  red false 4".into())
    );
    assert_eq!(next(&mut ann).await, form());
    let late = ann.dialog_click(0, &[]).unwrap();
    assert_eq!(next(&mut ann).await, Seen::DialogCleared);
    ann.send_packet(&late).await.unwrap();
    assert_eq!(seen(&mut ann, 500).await, []);
    instance.shutdown().await;
}

#[tokio::test]
async fn an_operator_shows_and_closes_a_vanilla_dialog() {
    let lists = Lists::new("dialog");
    let instance = common::start(&offline(&lists, TWO_WORLDS)).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    seen(&mut ann, 400).await;
    // The third entry of the dialog registry of the vanilla data.
    assert_eq!(
        run(&mut ann, "dialog show Ann server_links").await,
        [Seen::RegistryDialog(2), message("Displayed dialog to Ann")]
    );
    assert_eq!(
        run(&mut ann, "dialog clear @s").await,
        [Seen::DialogCleared, message("Cleared dialog for Ann")]
    );
    assert_eq!(
        run(&mut ann, "dialog show Ann minecraft:nope").await,
        [message("Unknown dialog `minecraft:nope`")]
    );
    instance.shutdown().await;
}
