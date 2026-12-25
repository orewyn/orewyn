//! Chat between clients, and the chat event of plugins (milestone 0.2.4).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::clients::{SCOPES, only};
use common::movement::PATIENCE;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, seen};
use orewyn::tools::testclient::{Seen, TestClient};

fn said(line: &str) -> Seen {
    Seen::Message(line.to_owned())
}

/// The messages that reach a client within a short time.
async fn heard(client: &mut TestClient) -> Vec<Seen> {
    seen(client, 800).await
}

#[tokio::test]
async fn players_hear_each_other_and_text_is_never_markup() {
    let instance = common::start("online-mode = false\ngamemode = \"spectator\"\n").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    ann.say("hello <red> {name}").await.unwrap();
    let line = said("<Ann> hello <red> {name}");
    assert_eq!(heard(&mut ann).await, std::slice::from_ref(&line));
    assert_eq!(heard(&mut bob).await, [line]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_who_floods_the_chat_is_disconnected() {
    let instance = common::start("online-mode = false\n").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    for n in 0..12 {
        // The instance may close the connection before the last message.
        let _ = ann.say(&format!("{n}")).await;
    }
    let mut kicked = false;
    while let Ok(Some(s)) = ann.next_seen(PATIENCE).await {
        if matches!(s, Seen::Disconnected(_)) {
            kicked = true;
            break;
        }
    }
    assert!(kicked);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_cancels_changes_and_formats_chat_and_picks_who_hears_it() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:chat", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let (mut cat, _) = join(&instance, "Cat").await;
        // The join event of Cat runs in the tick after the join.
        heard(&mut ann).await;
        ann.say("secret").await.unwrap();
        ann.say("shout hi").await.unwrap();
        assert_eq!(heard(&mut ann).await, [said("[gold][Ann] HI")], "{scope}");
        assert_eq!(heard(&mut cat).await, [], "{scope}");
        instance.shutdown().await;
    }
}

/// A decision on one field leaves the recipients as they were
/// (orewyn/orewyn#972), and a set that decisions emptied stays empty.
#[tokio::test]
async fn a_decision_on_the_format_or_message_alone_keeps_every_recipient() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:chat", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let (mut bob, _) = join(&instance, "Bob").await;
        heard(&mut ann).await;
        for (typed, line) in [("hi", "[gold][Ann] hi"), ("only psst", "<Ann> psst")] {
            ann.say(typed).await.unwrap();
            assert_eq!(heard(&mut ann).await, [said(line)], "{scope}");
            assert_eq!(heard(&mut bob).await, [said(line)], "{scope}");
        }
        instance.shutdown().await;

        let instance = plugins::start(&only("test:chat", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        heard(&mut ann).await;
        ann.say("mumble").await.unwrap();
        assert_eq!(heard(&mut ann).await, [], "{scope}");
        instance.shutdown().await;
    }
}
