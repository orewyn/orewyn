//! Chat between clients, and the chat event of plugins (milestone 0.2.4).

use crate::common;

mod held;
pub(crate) mod signed;

use common::clients::only;
use common::movement::PATIENCE;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, message, seen};
use orewyn::tools::testclient::{Seen, TestClient};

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
    let line = message("<Ann> hello <red> {name}");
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

/// orewyn/orewyn#2841: the two limits are keys of the config. With 1 second the first
/// message is one too many; with 0 nothing is.
#[tokio::test]
async fn chat_and_commands_take_their_own_spam_limits() {
    for (chat, commands) in [(1, 0), (0, 1)] {
        let config = format!(
            "online-mode = false\nchat-spam-threshold-seconds = {chat}\n\
             command-spam-threshold-seconds = {commands}\n"
        );
        let instance = common::start(&config).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        for _ in 0..30 {
            if commands == 0 {
                ann.command("help").await.unwrap();
            } else {
                ann.say("hi").await.unwrap();
            }
        }
        // Still connected: the limit that is off let all thirty through.
        heard(&mut ann).await;
        // The instance may close the connection before the send returns.
        let _ = if chat == 1 {
            ann.say("one").await
        } else {
            ann.command("help").await
        };
        assert!(kicked(&mut ann, "disconnect.spam").await);
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_cancels_changes_and_formats_chat_and_picks_who_hears_it() {
    let instance = plugins::start(&only("test:chat"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut cat, _) = join(&instance, "Cat").await;
    // The join event of Cat runs in the tick after the join.
    heard(&mut ann).await;
    ann.say("secret").await.unwrap();
    ann.say("shout hi").await.unwrap();
    assert_eq!(heard(&mut ann).await, [message("[gold][Ann] HI")]);
    assert_eq!(heard(&mut cat).await, []);
    instance.shutdown().await;
}

/// A decision on one field leaves the recipients as they were
/// (orewyn/orewyn#972), and a set that decisions emptied stays empty.
#[tokio::test]
async fn a_decision_on_the_format_or_message_alone_keeps_every_recipient() {
    let instance = plugins::start(&only("test:chat"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    heard(&mut ann).await;
    for (typed, line) in [("hi", "[gold][Ann] hi"), ("only psst", "<Ann> psst")] {
        ann.say(typed).await.unwrap();
        assert_eq!(heard(&mut ann).await, [message(line)]);
        assert_eq!(heard(&mut bob).await, [message(line)]);
    }
    instance.shutdown().await;

    let instance = plugins::start(&only("test:chat"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    heard(&mut ann).await;
    ann.say("mumble").await.unwrap();
    assert_eq!(heard(&mut ann).await, []);
    instance.shutdown().await;
}

/// Whether the instance disconnects the client soon, and with which translation key.
async fn kicked(client: &mut TestClient, key: &str) -> bool {
    while let Ok(Some(s)) = client.next_seen(PATIENCE).await {
        if let Seen::Disconnected(why) = s {
            return why.contains(key);
        }
    }
    false
}

/// orewyn/orewyn#1422: requests for completions were never counted. A client sends one
/// with each key typed, so a long command does not disconnect.
#[tokio::test]
async fn a_player_who_floods_completions_is_disconnected() {
    let instance = common::start("online-mode = false\n").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    for _ in 0..100 {
        ann.complete("/msg A").await.unwrap();
    }
    ann.say("typed").await.unwrap();
    assert!(heard(&mut ann).await.contains(&message("<Ann> typed")));
    for _ in 0..600 {
        // The instance may close the connection before the last request.
        let _ = ann.complete("/msg A").await;
    }
    assert!(kicked(&mut ann, "disconnect.spam").await);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_completion_of_a_line_with_an_illegal_character_is_refused() {
    let instance = common::start("online-mode = false\n").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.complete("/msg \u{a7}c").await.unwrap();
    assert!(kicked(&mut ann, "multiplayer.disconnect.illegal_characters").await);
    instance.shutdown().await;
}
