//! What vanilla refuses of signed chat, and how.

use orewyn::tools::testclient::protocol::VarInt;
use orewyn::tools::testclient::protocol::generated::play::serverbound::ChatAck;
use orewyn::tools::testclient::{Seen, StubSessionService, Tamper, TestClient};

use super::{ANN, BOB, from_now, lines, signer, start};
use crate::common::movement::PATIENCE;
use crate::common::worlds::{message, seen};

/// The translation key that the instance disconnects the client with.
async fn disconnected(client: &mut TestClient) -> String {
    while let Some(s) = client.next_seen(PATIENCE).await.unwrap() {
        if let Seen::Disconnected(why) = s {
            return why;
        }
    }
    panic!("not disconnected");
}

/// Says `text` with `tamper`, and expects the red line `key` and nothing else.
async fn refused(client: &mut TestClient, (text, tamper): (&str, Tamper), key: &str) {
    client.say_tampered(text, tamper).await.unwrap();
    let red = message(&format!("[red]{key}"));
    assert_eq!(seen(client, 800).await, [red], "{text}");
}

#[tokio::test]
async fn a_wrong_signature_or_an_older_time_breaks_the_chain() {
    let stub = StubSessionService::start().await.unwrap();
    let instance = start(&stub, "").await;
    let mut bob = signer(&instance, &stub, ("Bob", BOB)).await;
    for (tamper, key) in [
        (Tamper::Signature, "chat.disabled.invalid_signature"),
        (Tamper::Timestamp(1), "chat.disabled.out_of_order_chat"),
    ] {
        let mut ann = signer(&instance, &stub, ("Ann", ANN)).await;
        seen(&mut bob, 300).await;
        bob.take_chat();
        ann.say("first").await.unwrap();
        assert_eq!(lines(&mut ann).await.len(), 1);
        refused(&mut ann, ("wrong", tamper), key).await;
        let broken = "chat.disabled.chain_broken";
        refused(&mut ann, ("after", Tamper::No), broken).await;
        assert_eq!(lines(&mut bob).await.len(), 1, "only the first");
        drop(ann);
        seen(&mut bob, 500).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn an_expired_key_cannot_chat() {
    let stub = StubSessionService::start().await.unwrap();
    let instance = start(&stub, "").await;
    let mut ann = signer(&instance, &stub, ("Ann", ANN)).await;
    let key = stub.player_key(ANN, from_now(-1)).unwrap();
    // A later expiry than none: the first session of the connection is taken.
    drop(ann);
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let (client, _) = super::enter(instance.local_addr(), &stub, ("Ann", ANN)).await;
    ann = client;
    ann.chat_session(key).await.unwrap();
    seen(&mut ann, 300).await;
    let expired = "chat.disabled.expiredProfileKey";
    refused(&mut ann, ("late", Tamper::No), expired).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_key_that_is_older_or_not_signed_by_mojang_disconnects() {
    let stub = StubSessionService::start().await.unwrap();
    let other = StubSessionService::start().await.unwrap();
    let instance = start(&stub, "").await;
    let mut ann = signer(&instance, &stub, ("Ann", ANN)).await;
    let older = stub.player_key(ANN, from_now(60)).unwrap();
    ann.chat_session(older).await.unwrap();
    let why = disconnected(&mut ann).await;
    assert_eq!(why, "multiplayer.disconnect.expired_public_key");

    let (mut bob, _) = super::enter(instance.local_addr(), &stub, ("Bob", BOB)).await;
    let forged = other.player_key(BOB, from_now(3600)).unwrap();
    bob.chat_session(forged).await.unwrap();
    let why = disconnected(&mut bob).await;
    assert_eq!(why, "multiplayer.disconnect.invalid_public_key_signature");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_acknowledgement_of_nothing_that_was_sent_disconnects() {
    let stub = StubSessionService::start().await.unwrap();
    let instance = start(&stub, "").await;
    let failed = "multiplayer.disconnect.chat_validation_failed";
    let mut ann = signer(&instance, &stub, ("Ann", ANN)).await;
    ann.say_tampered("seen", Tamper::Acknowledgement)
        .await
        .unwrap();
    assert_eq!(disconnected(&mut ann).await, failed);

    let mut bob = signer(&instance, &stub, ("Bob", BOB)).await;
    bob.send_packet(&ChatAck { offset: VarInt(1) })
        .await
        .unwrap();
    assert_eq!(disconnected(&mut bob).await, failed);
    instance.shutdown().await;
}
