//! The signatures of command messages (orewyn/orewyn#2623).

use crate::common::clock;
use orewyn::tools::testclient::{ChatKind, Seen, StubSessionService, Tamper, TestClient};

use super::{ANN, BOB, enter, line, lines, online, signer, start};
use crate::common;
use crate::common::movement::PATIENCE;
use crate::common::worlds::{messages_until, nothing_for, seen};
use common::clients::only;
use common::plugins;
use std::time::Duration;

const REFUSED: &str = "[red]chat.disabled.invalid_command_signature";

/// Waits until `client` is told that its command was refused, and nothing before.
async fn refused(client: &mut TestClient) {
    let said = messages_until(client, REFUSED, PATIENCE).await;
    assert_eq!(said, [REFUSED]);
}

#[tokio::test]
async fn a_native_private_message_and_say_reach_their_readers_signed() {
    let stub = StubSessionService::start().await.unwrap();
    let instance = start(&stub, "").await;
    let mut ann = signer(&instance, &stub, ("Ann", ANN)).await;
    let mut bob = signer(&instance, &stub, ("Bob", BOB)).await;
    lines(&mut ann, 0).await;
    ann.signed_command("msg Bob hi there", ("message", "hi there"))
        .await
        .unwrap();
    let incoming = "Ann whispers to you: hi there";
    let outgoing = "You whisper to Bob: hi there";
    assert_eq!(
        lines(&mut bob, 1).await,
        [line(ChatKind::Signed, incoming, Some(ANN))]
    );
    assert_eq!(
        lines(&mut ann, 1).await,
        [line(ChatKind::Signed, outgoing, Some(ANN))]
    );
    // The chain goes on, for chat and for commands.
    ann.say("after").await.unwrap();
    let said = [line(ChatKind::Signed, "<Ann> after", Some(ANN))];
    assert_eq!(lines(&mut bob, 1).await, said);
    ann.signed_command("me waves", ("action", "waves"))
        .await
        .unwrap();
    let emote = [line(ChatKind::Signed, "* Ann waves", Some(ANN))];
    assert_eq!(lines(&mut bob, 1).await, emote);
    instance.shutdown().await;
}

#[tokio::test]
async fn require_refuses_a_message_without_a_valid_signature() {
    let stub = StubSessionService::start().await.unwrap();
    let instance = start(&stub, "").await;
    let (mut cat, _) = enter(instance.local_addr(), &stub, ("Cat", super::CAT)).await;
    let mut ann = signer(&instance, &stub, ("Ann", ANN)).await;
    seen(&mut cat, 300).await;
    cat.command("msg Ann hi").await.unwrap();
    refused(&mut cat).await;
    ann.command("msg Cat hi").await.unwrap();
    refused(&mut ann).await;
    ann.signed_command_tampered("msg Cat hi", ("message", "hi"), Tamper::Signature)
        .await
        .unwrap();
    refused(&mut ann).await;
    nothing_for(&mut cat, 800, |s| matches!(s, Seen::Message(_))).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sends_a_message_on_signed_and_a_changed_text_disguised() {
    let stub = StubSessionService::start().await.unwrap();
    let cache = common::user_cache();
    let extra = format!("user-cache-file = {cache:?}\n{}", online(&stub));
    let instance = plugins::start(&only("test:chat"), &extra).await;
    clock::sleep(Duration::from_secs(1)).await;
    let mut ann = signer(&instance, &stub, ("Ann", ANN)).await;
    let mut bob = signer(&instance, &stub, ("Bob", BOB)).await;
    lines(&mut ann, 0).await;
    for (typed, shown, kind, sender) in [
        ("hi", "hi", ChatKind::Signed, Some(ANN)),
        ("shout hi", "HI", ChatKind::Disguised, None),
        ("again", "again", ChatKind::Signed, Some(ANN)),
    ] {
        let command = format!("pm Bob {typed}");
        ann.signed_command(&command, ("message", typed))
            .await
            .unwrap();
        let incoming = format!("Ann whispers to you: {shown}");
        let outgoing = format!("You whisper to Bob: {shown}");
        assert_eq!(lines(&mut bob, 1).await, [line(kind, &incoming, sender)]);
        assert_eq!(lines(&mut ann, 1).await, [line(kind, &outgoing, sender)]);
    }
    instance.shutdown().await;
}
